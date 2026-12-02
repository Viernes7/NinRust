//! `System` implementation for the Mega Drive.

use ninrust_core::state_format::{StateReader, StateWriter};
use ninrust_core::{
    Button, CoreError, CoreResult, FrameBuffer, InputState, System, SystemInfo, SystemKind,
    decode_state, encode_state,
};

use super::{MdRegion, MegaDrive, SAMPLE_RATE, STATE_VERSION};
use crate::io::{adapter_for, button};
use crate::m68k::M68k;
use crate::z80::Z80;

/// Core buttons read by the Mega Drive (see [`PAD_MAP`] for the mapping).
const BUTTONS: [Button; 12] = [
    Button::Up,
    Button::Down,
    Button::Left,
    Button::Right,
    Button::A,
    Button::B,
    Button::C,
    Button::Start,
    Button::L,
    Button::R,
    Button::Z,
    Button::Select,
];

/// Core button to Mega Drive pad bit. The mapping is chosen so that the
/// keyboard keys Z X C (core A B C) are the pad's A B C: pad A <- core B,
/// pad B <- core A, pad C <- core C, pad X <- L, pad Y <- R, pad Z <- Z,
/// Mode <- Select, Start <- Start.
const PAD_MAP: [(Button, u16); 12] = [
    (Button::Up, button::UP),
    (Button::Down, button::DOWN),
    (Button::Left, button::LEFT),
    (Button::Right, button::RIGHT),
    (Button::B, button::A),
    (Button::A, button::B),
    (Button::C, button::C),
    (Button::Start, button::START),
    (Button::L, button::X),
    (Button::R, button::Y),
    (Button::Z, button::Z),
    (Button::Select, button::MODE),
];

fn pad_mask(input: &InputState, player: usize) -> u16 {
    PAD_MAP
        .iter()
        .filter(|(b, _)| input.is_pressed(player, *b))
        .fold(0, |m, (_, bit)| m | bit)
}

impl MegaDrive {
    fn adapter(&self) -> Option<crate::io::AdapterKind> {
        let h = self.bus.cart.header();
        adapter_for(&h.io_support, &h.product_code)
    }

    /// Plugs in the four-player adapter the header (or table) declares.
    fn attach_adapter(&mut self) {
        if let Some(kind) = self.adapter() {
            self.bus.io.attach_multipad(kind);
        }
    }
}

impl System for MegaDrive {
    fn info(&self) -> SystemInfo {
        let frame_rate = if self.region.is_pal() { 49.70 } else { 59.92 };
        SystemInfo {
            kind: SystemKind::MegaDrive,
            width: 320,
            height: 224,
            frame_rate,
            sample_rate: SAMPLE_RATE,
            buttons: &BUTTONS,
            max_players: 4,
        }
    }

    fn reset(&mut self) {
        let saved = self.bus.cart.battery_ram().map(<[u8]>::to_vec);
        if let Ok(mut bus) = self.fresh_bus() {
            if let Some(ram) = saved {
                bus.cart.load_battery_ram(&ram);
            }
            let mut m68k = M68k::new();
            m68k.set_line_ops_as_branch(self.m68k.line_ops_as_branch());
            m68k.reset(&mut bus);
            self.m68k = m68k;
            self.z80 = Z80::new();
            self.bus = bus;
            self.m68k_credit = 0;
            self.z80_credit = 0;
            self.psg_credit = 0;
            self.synced = 0;
        }
    }

    fn players(&self) -> u8 {
        if self.adapter().is_some() { 4 } else { 2 }
    }

    fn run_frame(&mut self, input: &InputState) {
        self.attach_adapter();
        let ports = if self.bus.io.multipad().is_some() {
            4
        } else {
            2
        };
        for port in 0..ports {
            self.bus.io.set_buttons(port, pad_mask(input, port));
        }
        self.bus.set_pointer(input.pointer());
        self.run_until_frame();
    }

    fn frame(&self) -> &FrameBuffer {
        self.bus.vdp.frame()
    }

    fn drain_audio(&mut self, out: &mut Vec<i16>) {
        self.bus.mixer.drain(out);
    }

    fn save_state(&self) -> Vec<u8> {
        let mut w = StateWriter::new();
        w.write_u8(self.region.to_u8());
        self.m68k.save_state(&mut w);
        self.z80.save_state(&mut w);
        self.bus.save_state(&mut w);
        w.write_i32(self.m68k_credit);
        w.write_i32(self.z80_credit);
        w.write_u32(self.psg_credit);
        w.write_u32(self.synced);
        self.bus.io.save_gun_state(&mut w);
        self.bus.vdp.save_gun_state(&mut w);
        self.bus.save_pointer(&mut w);
        self.bus.cart.save_mapper_state(&mut w);
        self.bus.cart.save_eeprom_state(&mut w);
        self.bus.mixer.save_state(&mut w);
        // Optional trailer: only games with a four-player adapter.
        self.bus.io.save_multipad_state(&mut w);
        encode_state(
            STATE_VERSION,
            SystemKind::MegaDrive,
            self.rom_crc32(),
            &w.into_bytes(),
        )
    }

    fn load_state(&mut self, data: &[u8]) -> CoreResult<()> {
        let (header, payload) = decode_state(data, SystemKind::MegaDrive, self.rom_crc32())?;
        if !(1..=STATE_VERSION).contains(&header.version) {
            return Err(CoreError::StateMismatch(
                "Unsupported save state version.".to_string(),
            ));
        }
        let mut r = StateReader::new(payload);
        if MdRegion::from_u8(r.read_u8()?) != Some(self.region) {
            return Err(CoreError::StateMismatch(
                "This save state was made for another console region.".to_string(),
            ));
        }
        let mut bus = self.fresh_bus()?;
        let mut m68k = M68k::new();
        m68k.set_line_ops_as_branch(self.m68k.line_ops_as_branch());
        let mut z80 = Z80::new();
        m68k.load_state(&mut r)?;
        z80.load_state(&mut r)?;
        bus.load_state(&mut r)?;
        let (mc, zc, pc, sy) = (r.read_i32()?, r.read_i32()?, r.read_u32()?, r.read_u32()?);
        if header.version >= 2 {
            bus.io.load_gun_state(&mut r)?;
            bus.vdp.load_gun_state(&mut r)?;
            bus.load_pointer(&mut r)?;
        }
        if header.version >= 3 {
            bus.cart.load_mapper_state(&mut r)?;
            bus.cart.load_eeprom_state(&mut r)?;
        }
        if header.version >= 4 {
            bus.mixer.load_state(&mut r)?;
            if let Some(kind) = adapter_for(
                &bus.cart.header().io_support,
                &bus.cart.header().product_code,
            ) {
                bus.io.attach_multipad(kind);
                bus.io.load_multipad_state(&mut r)?;
            }
        }
        self.m68k = m68k;
        self.z80 = z80;
        self.bus = bus;
        self.m68k_credit = mc;
        self.z80_credit = zc;
        self.psg_credit = pc;
        self.synced = sy;
        Ok(())
    }

    fn battery_ram(&self) -> Option<&[u8]> {
        self.bus.cart.battery_ram()
    }

    fn load_battery_ram(&mut self, data: &[u8]) -> CoreResult<()> {
        self.bus.cart.load_battery_ram(data);
        Ok(())
    }

    fn take_battery_dirty(&mut self) -> bool {
        self.bus.cart.take_dirty()
    }
}
