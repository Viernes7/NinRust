//! Wire message types of the LAN protocol. Encoding lives in `proto_codec`.

use ninrust_core::SystemKind;

/// Magic bytes that start every message.
pub const MAGIC: [u8; 4] = *b"NRNP";
/// Protocol version carried in every header; a different value is rejected.
pub const PROTOCOL_VERSION: u16 = 1;
/// Header size: magic (4) + version (2) + kind (1) + payload length (4).
pub const HEADER_LEN: usize = 11;
/// Largest accepted payload of one message (TCP).
pub const MAX_MESSAGE: usize = 4 * 1024 * 1024;
/// State blobs larger than this are split into [`Message::StateChunk`]s.
pub const CHUNK_SIZE: usize = 60 * 1024;
/// Number of past frames repeated in every input packet.
pub const INPUT_REDUNDANCY: usize = 8;
/// Longest accepted name or version string, in bytes.
pub const MAX_TEXT: usize = 64;
/// Version of this application, compared on handshake (D3).
pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

/// Decoding or chunk-assembly failure. Decoding never panics.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ProtoError {
    /// Fewer bytes than the message announces.
    #[error("Message is truncated.")]
    Truncated,
    /// The magic bytes are wrong.
    #[error("Not a NinRust message.")]
    BadMagic,
    /// The protocol version differs.
    #[error("Unsupported protocol version {0}.")]
    Version(u16),
    /// Unknown message kind.
    #[error("Unknown message kind {0}.")]
    UnknownKind(u8),
    /// The declared length is above the limit.
    #[error("Message is too large.")]
    TooLarge,
    /// A field holds an invalid value.
    #[error("Invalid field: {0}.")]
    Invalid(&'static str),
    /// Extra bytes after the payload.
    #[error("Unexpected trailing bytes.")]
    Trailing,
}

/// Why a join request was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RejectReason {
    /// Different protocol version.
    Protocol,
    /// Different application version (D3).
    AppVersion,
    /// Different ROM.
    RomMismatch,
    /// Wrong or missing password.
    Password,
    /// No free seat.
    Full,
    /// The host cannot accept players now.
    Busy,
}

/// Control commands sent by the host.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ControlKind {
    /// Reset the game.
    Reset,
    /// Resend the full state.
    Resync,
    /// Start running frames.
    Start,
    /// Pause the game.
    Pause,
}

/// Periodic LAN announcement of an open game.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Announce {
    /// Display name of the party.
    pub party: String,
    /// Whether a password is required.
    pub has_password: bool,
    /// System of the game.
    pub system: SystemKind,
    /// CRC32 of the ROM.
    pub rom_crc: u32,
    /// ROM length in bytes.
    pub rom_len: u32,
    /// Players currently seated.
    pub players: u8,
    /// Seats of the game.
    pub max_players: u8,
    /// TCP port to connect to.
    pub tcp_port: u16,
    /// Application version of the host.
    pub app_version: String,
}

/// First message of a joining player.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hello {
    /// Player name.
    pub name: String,
    /// CRC32 of the player's ROM.
    pub rom_crc: u32,
    /// ROM length in bytes.
    pub rom_len: u32,
    /// Application version of the player.
    pub app_version: String,
}

/// Password challenge sent by the host.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Challenge {
    /// Random salt.
    pub salt: [u8; 16],
    /// Random nonce.
    pub nonce: [u8; 16],
}

/// Initial state of a game (possibly with battery RAM).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StateBlob {
    /// Frame the state belongs to.
    pub frame: u32,
    /// Serialized core state.
    pub state: Vec<u8>,
    /// Battery RAM, if any.
    pub sram: Option<Vec<u8>>,
}

/// One slice of an encoded [`StateBlob`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StateChunk {
    /// Index of this slice.
    pub index: u32,
    /// Total number of slices.
    pub total: u32,
    /// Bytes of this slice.
    pub data: Vec<u8>,
}

/// Every message of the protocol.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Message {
    /// Open-game announcement (UDP).
    Announce(Announce),
    /// Join request.
    Hello(Hello),
    /// Password challenge.
    Challenge(Challenge),
    /// Password proof (HMAC-SHA256).
    Proof {
        /// The 32-byte MAC.
        mac: [u8; 32],
    },
    /// Join accepted.
    Welcome {
        /// Seat given to the player.
        seat: u8,
        /// Input delay in frames.
        delay: u8,
        /// Players currently seated.
        players: u8,
    },
    /// Join refused.
    Reject {
        /// Reason.
        reason: RejectReason,
    },
    /// Whole state in one message.
    StateBlob(StateBlob),
    /// Slice of a large state.
    StateChunk(StateChunk),
    /// Inputs of one seat, newest last (UDP).
    InputPacket {
        /// Seat of the sender.
        seat: u8,
        /// Frame of `masks[0]`.
        first_frame: u32,
        /// Button masks, 1 to 8 entries.
        masks: Vec<u16>,
    },
    /// Checksum of an executed frame.
    CrcReport {
        /// Frame number.
        frame: u32,
        /// CRC of the emulation state.
        crc: u32,
    },
    /// Host command.
    Control(ControlKind),
    /// Orderly goodbye.
    Bye,
}

/// Wire code of a system.
pub fn system_code(kind: SystemKind) -> u8 {
    match kind {
        SystemKind::GameBoy => 0,
        SystemKind::GameBoyColor => 1,
        SystemKind::Nes => 2,
        SystemKind::GameBoyAdvance => 3,
        SystemKind::MegaDrive => 4,
        SystemKind::Snes => 5,
    }
}

/// System for a wire code.
pub fn system_from_code(code: u8) -> Option<SystemKind> {
    SystemKind::ALL
        .iter()
        .copied()
        .find(|k| system_code(*k) == code)
}

/// D3: refuses a peer whose application version differs from ours.
pub fn check_app_version(theirs: &str) -> Result<(), RejectReason> {
    if theirs == APP_VERSION {
        Ok(())
    } else {
        Err(RejectReason::AppVersion)
    }
}

/// Splits a state into slices of at most [`CHUNK_SIZE`] bytes. States that
/// fit are sent as a single [`Message::StateBlob`].
pub fn split_state(blob: &StateBlob) -> Vec<Message> {
    let bytes = Message::StateBlob(blob.clone()).encode();
    if bytes.len() <= CHUNK_SIZE {
        return vec![Message::StateBlob(blob.clone())];
    }
    let total = bytes.len().div_ceil(CHUNK_SIZE) as u32;
    bytes
        .chunks(CHUNK_SIZE)
        .enumerate()
        .map(|(i, c)| {
            Message::StateChunk(StateChunk {
                index: i as u32,
                total,
                data: c.to_vec(),
            })
        })
        .collect()
}

/// Reassembles [`StateChunk`]s received in order.
#[derive(Debug, Default)]
pub struct StateAssembler {
    total: u32,
    next: u32,
    buf: Vec<u8>,
}

impl StateAssembler {
    /// Creates an empty assembler.
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds a slice; returns the state once the last slice arrived.
    pub fn push(&mut self, chunk: StateChunk) -> Result<Option<StateBlob>, ProtoError> {
        if chunk.index == 0 {
            if chunk.total == 0 || chunk.total as usize > MAX_MESSAGE / CHUNK_SIZE + 2 {
                return Err(ProtoError::Invalid("chunk total"));
            }
            self.total = chunk.total;
            self.next = 0;
            self.buf.clear();
        }
        if self.total == 0 || chunk.index != self.next || chunk.total != self.total {
            return Err(ProtoError::Invalid("chunk order"));
        }
        if chunk.data.len() > CHUNK_SIZE || self.buf.len() + chunk.data.len() > MAX_MESSAGE {
            return Err(ProtoError::TooLarge);
        }
        self.buf.extend_from_slice(&chunk.data);
        self.next += 1;
        if self.next < self.total {
            return Ok(None);
        }
        self.total = 0;
        match Message::decode(&std::mem::take(&mut self.buf))? {
            Message::StateBlob(b) => Ok(Some(b)),
            _ => Err(ProtoError::Invalid("chunked message")),
        }
    }
}
