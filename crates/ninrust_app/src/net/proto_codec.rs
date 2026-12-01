//! Hand-written little-endian binary codec for [`Message`].

use super::proto::{
    Announce, Challenge, ControlKind, HEADER_LEN, Hello, INPUT_REDUNDANCY, MAGIC, MAX_MESSAGE,
    MAX_TEXT, Message, PROTOCOL_VERSION, ProtoError, RejectReason, StateBlob, StateChunk,
    system_code, system_from_code,
};

const K_ANNOUNCE: u8 = 1;
const K_HELLO: u8 = 2;
const K_CHALLENGE: u8 = 3;
const K_PROOF: u8 = 4;
const K_WELCOME: u8 = 5;
const K_REJECT: u8 = 6;
const K_STATE: u8 = 7;
const K_CHUNK: u8 = 8;
const K_INPUT: u8 = 9;
const K_CRC: u8 = 10;
const K_CONTROL: u8 = 11;
const K_BYE: u8 = 12;

const REASONS: [RejectReason; 6] = [
    RejectReason::Protocol,
    RejectReason::AppVersion,
    RejectReason::RomMismatch,
    RejectReason::Password,
    RejectReason::Full,
    RejectReason::Busy,
];
const CONTROLS: [ControlKind; 4] = [
    ControlKind::Reset,
    ControlKind::Resync,
    ControlKind::Start,
    ControlKind::Pause,
];

/// Bounds-checked reader over a payload.
struct Reader<'a> {
    buf: &'a [u8],
}

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], ProtoError> {
        if self.buf.len() < n {
            return Err(ProtoError::Truncated);
        }
        let (head, tail) = self.buf.split_at(n);
        self.buf = tail;
        Ok(head)
    }
    fn u8(&mut self) -> Result<u8, ProtoError> {
        Ok(self.take(1)?[0])
    }
    fn u16(&mut self) -> Result<u16, ProtoError> {
        let b = self.take(2)?;
        Ok(u16::from_le_bytes([b[0], b[1]]))
    }
    fn u32(&mut self) -> Result<u32, ProtoError> {
        let b = self.take(4)?;
        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }
    fn array<const N: usize>(&mut self) -> Result<[u8; N], ProtoError> {
        let mut out = [0u8; N];
        out.copy_from_slice(self.take(N)?);
        Ok(out)
    }
    fn flag(&mut self) -> Result<bool, ProtoError> {
        match self.u8()? {
            0 => Ok(false),
            1 => Ok(true),
            _ => Err(ProtoError::Invalid("flag")),
        }
    }
    fn text(&mut self) -> Result<String, ProtoError> {
        let len = self.u16()? as usize;
        if len > MAX_TEXT {
            return Err(ProtoError::Invalid("text length"));
        }
        String::from_utf8(self.take(len)?.to_vec()).map_err(|_| ProtoError::Invalid("utf-8"))
    }
    fn bytes(&mut self) -> Result<Vec<u8>, ProtoError> {
        let len = self.u32()? as usize;
        if len > MAX_MESSAGE {
            return Err(ProtoError::TooLarge);
        }
        Ok(self.take(len)?.to_vec())
    }
}

fn put_u16(out: &mut Vec<u8>, v: u16) {
    out.extend_from_slice(&v.to_le_bytes());
}
fn put_u32(out: &mut Vec<u8>, v: u32) {
    out.extend_from_slice(&v.to_le_bytes());
}
fn put_text(out: &mut Vec<u8>, s: &str) {
    let mut end = s.len().min(MAX_TEXT);
    while !s.is_char_boundary(end) {
        end -= 1;
    }
    put_u16(out, end as u16);
    out.extend_from_slice(&s.as_bytes()[..end]);
}
fn put_bytes(out: &mut Vec<u8>, b: &[u8]) {
    put_u32(out, b.len() as u32);
    out.extend_from_slice(b);
}

impl Message {
    /// Encodes the message with its header. Texts are cut to 64 bytes.
    pub fn encode(&self) -> Vec<u8> {
        let mut p = Vec::new();
        let kind = match self {
            Message::Announce(a) => {
                put_text(&mut p, &a.party);
                p.push(a.has_password as u8);
                p.push(system_code(a.system));
                put_u32(&mut p, a.rom_crc);
                put_u32(&mut p, a.rom_len);
                p.extend_from_slice(&[a.players, a.max_players]);
                put_u16(&mut p, a.tcp_port);
                put_text(&mut p, &a.app_version);
                K_ANNOUNCE
            }
            Message::Hello(h) => {
                put_text(&mut p, &h.name);
                put_u32(&mut p, h.rom_crc);
                put_u32(&mut p, h.rom_len);
                put_text(&mut p, &h.app_version);
                K_HELLO
            }
            Message::Challenge(c) => {
                p.extend_from_slice(&c.salt);
                p.extend_from_slice(&c.nonce);
                K_CHALLENGE
            }
            Message::Proof { mac } => {
                p.extend_from_slice(mac);
                K_PROOF
            }
            Message::Welcome {
                seat,
                delay,
                players,
            } => {
                p.extend_from_slice(&[*seat, *delay, *players]);
                K_WELCOME
            }
            Message::Reject { reason } => {
                p.push(REASONS.iter().position(|r| r == reason).unwrap_or(0) as u8);
                K_REJECT
            }
            Message::StateBlob(b) => {
                put_u32(&mut p, b.frame);
                put_bytes(&mut p, &b.state);
                match &b.sram {
                    Some(s) => {
                        p.push(1);
                        put_bytes(&mut p, s);
                    }
                    None => p.push(0),
                }
                K_STATE
            }
            Message::StateChunk(c) => {
                put_u32(&mut p, c.index);
                put_u32(&mut p, c.total);
                put_bytes(&mut p, &c.data);
                K_CHUNK
            }
            Message::InputPacket {
                seat,
                first_frame,
                masks,
            } => {
                p.push(*seat);
                put_u32(&mut p, *first_frame);
                let n = masks.len().min(INPUT_REDUNDANCY);
                p.push(n as u8);
                for m in &masks[..n] {
                    put_u16(&mut p, *m);
                }
                K_INPUT
            }
            Message::CrcReport { frame, crc } => {
                put_u32(&mut p, *frame);
                put_u32(&mut p, *crc);
                K_CRC
            }
            Message::Control(c) => {
                p.push(CONTROLS.iter().position(|x| x == c).unwrap_or(0) as u8);
                K_CONTROL
            }
            Message::Bye => K_BYE,
        };
        let mut out = Vec::with_capacity(HEADER_LEN + p.len());
        out.extend_from_slice(&MAGIC);
        put_u16(&mut out, PROTOCOL_VERSION);
        out.push(kind);
        put_u32(&mut out, p.len() as u32);
        out.extend_from_slice(&p);
        out
    }

    /// Total length (header + payload) announced by the first bytes of a
    /// stream; `Ok(None)` while the header is incomplete.
    pub fn peek_len(buf: &[u8]) -> Result<Option<usize>, ProtoError> {
        if buf.len() < HEADER_LEN {
            return Ok(None);
        }
        if buf[..4] != MAGIC {
            return Err(ProtoError::BadMagic);
        }
        let len = u32::from_le_bytes([buf[7], buf[8], buf[9], buf[10]]) as usize;
        if len > MAX_MESSAGE {
            return Err(ProtoError::TooLarge);
        }
        Ok(Some(HEADER_LEN + len))
    }

    /// Decodes exactly one message. Never panics on malformed input.
    pub fn decode(buf: &[u8]) -> Result<Message, ProtoError> {
        let total = Self::peek_len(buf)?.ok_or(ProtoError::Truncated)?;
        let version = u16::from_le_bytes([buf[4], buf[5]]);
        if version != PROTOCOL_VERSION {
            return Err(ProtoError::Version(version));
        }
        if buf.len() < total {
            return Err(ProtoError::Truncated);
        }
        if buf.len() > total {
            return Err(ProtoError::Trailing);
        }
        let mut r = Reader {
            buf: &buf[HEADER_LEN..],
        };
        let msg = decode_payload(buf[6], &mut r)?;
        if r.buf.is_empty() {
            Ok(msg)
        } else {
            Err(ProtoError::Trailing)
        }
    }
}

fn decode_payload(kind: u8, r: &mut Reader) -> Result<Message, ProtoError> {
    Ok(match kind {
        K_ANNOUNCE => {
            let party = r.text()?;
            let has_password = r.flag()?;
            let system = system_from_code(r.u8()?).ok_or(ProtoError::Invalid("system"))?;
            let rom_crc = r.u32()?;
            let rom_len = r.u32()?;
            let players = r.u8()?;
            let max_players = r.u8()?;
            if max_players == 0 || max_players > 4 || players > max_players {
                return Err(ProtoError::Invalid("players"));
            }
            Message::Announce(Announce {
                party,
                has_password,
                system,
                rom_crc,
                rom_len,
                players,
                max_players,
                tcp_port: r.u16()?,
                app_version: r.text()?,
            })
        }
        K_HELLO => Message::Hello(Hello {
            name: r.text()?,
            rom_crc: r.u32()?,
            rom_len: r.u32()?,
            app_version: r.text()?,
        }),
        K_CHALLENGE => Message::Challenge(Challenge {
            salt: r.array()?,
            nonce: r.array()?,
        }),
        K_PROOF => Message::Proof { mac: r.array()? },
        K_WELCOME => {
            let (seat, delay, players) = (r.u8()?, r.u8()?, r.u8()?);
            if seat > 3 || players > 4 || !(1..=16).contains(&delay) {
                return Err(ProtoError::Invalid("welcome"));
            }
            Message::Welcome {
                seat,
                delay,
                players,
            }
        }
        K_REJECT => Message::Reject {
            reason: *REASONS
                .get(r.u8()? as usize)
                .ok_or(ProtoError::Invalid("reason"))?,
        },
        K_STATE => {
            let frame = r.u32()?;
            let state = r.bytes()?;
            let sram = if r.flag()? { Some(r.bytes()?) } else { None };
            Message::StateBlob(StateBlob { frame, state, sram })
        }
        K_CHUNK => {
            let (index, total) = (r.u32()?, r.u32()?);
            if total == 0 || index >= total {
                return Err(ProtoError::Invalid("chunk index"));
            }
            Message::StateChunk(StateChunk {
                index,
                total,
                data: r.bytes()?,
            })
        }
        K_INPUT => {
            let seat = r.u8()?;
            let first_frame = r.u32()?;
            let n = r.u8()? as usize;
            if seat > 3 || n == 0 || n > INPUT_REDUNDANCY {
                return Err(ProtoError::Invalid("input packet"));
            }
            let masks = (0..n).map(|_| r.u16()).collect::<Result<Vec<_>, _>>()?;
            Message::InputPacket {
                seat,
                first_frame,
                masks,
            }
        }
        K_CRC => Message::CrcReport {
            frame: r.u32()?,
            crc: r.u32()?,
        },
        K_CONTROL => Message::Control(
            *CONTROLS
                .get(r.u8()? as usize)
                .ok_or(ProtoError::Invalid("control"))?,
        ),
        K_BYE => Message::Bye,
        other => return Err(ProtoError::UnknownKind(other)),
    })
}
