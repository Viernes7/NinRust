//! Local-network (LAN only) multiplayer: protocol, discovery, authentication
//! and lockstep sessions. This is the only module allowed to use `std::net`,
//! and no socket is opened until the user hosts or looks for a game.

pub mod auth;
pub mod discovery;
mod guest;
mod host;
pub mod link;
pub mod proto;
mod proto_codec;
mod seats;
pub mod session;

/// Address types for the UI, so `std::net` stays inside this module.
pub use std::net::{IpAddr, Ipv4Addr, SocketAddr};

pub use link::EmuLink;
pub use session::{
    AnnounceMode, EndReason, HostConfig, JoinConfig, NetEvent, NetSession, PlayerInfo, Timing,
};

#[cfg(test)]
mod tests_auth;
#[cfg(test)]
mod tests_discovery;
#[cfg(test)]
mod tests_proto;
#[cfg(test)]
mod tests_session;
