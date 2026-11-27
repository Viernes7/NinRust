//! cpal output stream, ring buffer and the producer-side sink.

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{SampleFormat, Stream, StreamConfig};
use ringbuf::traits::{Consumer, Observer, Producer, Split};
use ringbuf::{HeapCons, HeapProd, HeapRb};

use super::control::AudioControl;
use super::resampler::Resampler;
use super::{NO_DEVICE, NO_F32_FORMAT};
use crate::emu::pacing::target_queue_samples;
use crate::error::{AppError, AppResult};
use crate::logging;

/// Ring capacity as a multiple of the target queue length.
const RING_FACTOR: usize = 4;

/// The open audio stream. Owned by the UI thread; dropping it stops audio.
pub struct AudioOutput {
    _stream: Stream,
    device_rate: u32,
    channels: u16,
    control: AudioControl,
}

impl AudioOutput {
    /// Sample rate of the device stream in Hz.
    pub fn device_rate(&self) -> u32 {
        self.device_rate
    }

    /// Channel count of the device stream.
    pub fn channels(&self) -> u16 {
        self.channels
    }

    /// Volume/mute control shared with the audio callback.
    pub fn control(&self) -> &AudioControl {
        &self.control
    }
}

/// Producer side of the audio pipeline; lives on the emulation thread.
pub struct AudioSink {
    producer: HeapProd<f32>,
    resampler: Resampler,
    channels: usize,
    target: usize,
    stereo: Vec<f32>,
    mapped: Vec<f32>,
}

impl AudioSink {
    /// Resamples `samples` (interleaved stereo i16) and queues them.
    /// Samples that do not fit are dropped; this never blocks.
    pub fn push(&mut self, samples: &[i16]) {
        self.stereo.clear();
        self.mapped.clear();
        self.resampler.process(samples, &mut self.stereo);
        let channels = self.channels;
        for frame in self.stereo.chunks_exact(2) {
            let (l, r) = (frame[0], frame[1]);
            match channels {
                1 => self.mapped.push((l + r) * 0.5),
                2 => self.mapped.extend_from_slice(&[l, r]),
                n => {
                    self.mapped.extend_from_slice(&[l, r]);
                    self.mapped
                        .extend(std::iter::repeat_n(0.0, n.saturating_sub(2)));
                }
            }
        }
        let _ = self.producer.push_slice(&self.mapped);
    }

    /// Interleaved device samples currently waiting in the ring buffer.
    pub fn queued_samples(&self) -> usize {
        self.producer.occupied_len()
    }

    /// Queue length (in interleaved samples) the emulation should maintain.
    pub fn target_samples(&self) -> usize {
        self.target
    }
}

/// Opens the default output device and returns the stream and its sink.
pub fn open(
    source_rate: u32,
    latency_ms: u32,
    control: AudioControl,
) -> AppResult<(AudioOutput, AudioSink)> {
    let host = cpal::default_host();
    let device = host
        .default_output_device()
        .ok_or_else(|| AppError::Audio(NO_DEVICE.to_string()))?;
    let config = pick_config(&device)?;
    let device_rate = config.sample_rate;
    let channels = usize::from(config.channels).max(1);
    let target = target_queue_samples(latency_ms, device_rate, channels);
    let capacity = target.saturating_mul(RING_FACTOR).max(channels * 16);
    let (producer, consumer) = HeapRb::<f32>::new(capacity).split();
    let stream = build_stream(&device, config, consumer, control.clone())?;
    stream.play().map_err(audio_err)?;
    let output = AudioOutput {
        _stream: stream,
        device_rate,
        channels: config.channels,
        control,
    };
    let sink = AudioSink {
        producer,
        resampler: Resampler::new(source_rate, device_rate),
        channels,
        target,
        stereo: Vec::new(),
        mapped: Vec::new(),
    };
    Ok((output, sink))
}

fn audio_err(e: cpal::Error) -> AppError {
    AppError::Audio(e.to_string())
}

fn pick_config(device: &cpal::Device) -> AppResult<StreamConfig> {
    let default = device.default_output_config().map_err(audio_err)?;
    if default.sample_format() == SampleFormat::F32 {
        return Ok(default.config());
    }
    let ranges = device.supported_output_configs().map_err(audio_err)?;
    for range in ranges {
        if range.sample_format() != SampleFormat::F32 {
            continue;
        }
        if let Some(cfg) = range.try_with_standard_sample_rate() {
            return Ok(cfg.config());
        }
    }
    Err(AppError::Audio(NO_F32_FORMAT.to_string()))
}

fn build_stream(
    device: &cpal::Device,
    config: StreamConfig,
    mut consumer: HeapCons<f32>,
    control: AudioControl,
) -> AppResult<Stream> {
    device
        .build_output_stream(
            config,
            move |data: &mut [f32], _: &cpal::OutputCallbackInfo| {
                let popped = consumer.pop_slice(data);
                let (filled, rest) = data.split_at_mut(popped.min(data.len()));
                let gain = control.gain();
                for s in filled {
                    *s *= gain;
                }
                rest.fill(0.0);
            },
            |e: cpal::Error| logging::error(&format!("audio stream error: {e}")),
            None,
        )
        .map_err(audio_err)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::emu::{EmuHandle, test_pattern};
    use std::time::Duration;

    #[test]
    #[ignore = "requires a real audio output device"]
    fn audible_tone_plays() {
        let control = AudioControl::new(0.3, false);
        let (output, sink) = open(48000, 60, control).expect("open audio");
        println!(
            "device rate {} Hz, {} channels, target {} samples",
            output.device_rate(),
            output.channels(),
            sink.target_samples()
        );
        let mut handle = EmuHandle::spawn(test_pattern(), Some(sink), None).expect("spawn");
        std::thread::sleep(Duration::from_millis(1500));
        let frames = handle.with_frame(|f| f.number).unwrap_or(0);
        println!("frames emulated: {frames}");
        handle.shutdown();
        drop(output);
        assert!((60..=120).contains(&frames), "frames = {frames}");
    }
}
