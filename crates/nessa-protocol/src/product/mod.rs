//! The product protocol served at `/session`, as both ends of the socket see it.
//!
//! - `handshake` holds the version-overlap and refusal-to-close rules both
//!   ends of the handshake apply.
//! - `passive_read` owns the shared passive read transport conversion and the
//!   capped response encoder.
pub mod handshake;
pub mod passive_read;
