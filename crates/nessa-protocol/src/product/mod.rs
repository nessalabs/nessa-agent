//! The product protocol served at `/connection`, as both ends of the socket see it.
//!
//! - `handshake` holds the version-overlap and refusal-to-close rules both
//!   ends of the handshake apply.
pub mod handshake;
pub mod passive_read;
