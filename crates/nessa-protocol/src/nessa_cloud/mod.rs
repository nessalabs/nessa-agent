//! The Nessa Cloud contract a gateway, a phone, the device directory Worker
//! and the token issuer all speak: where the services are, what the issuer
//! signs, the canonical bytes a device record, a directory request and an
//! account introduction sign, and the fingerprint both screens show.
//!
//! ```text
//! protocol/defaults/nessa-cloud.json ──▶ defaults
//! issuer token (base64url payload . signature) ──▶ tokens ──▶ claims
//! DeviceRecord ──▶ devices::record_message ──▶ account and native signatures
//! phone key D ──▶ fingerprint ──▶ "F98D 04C0 7851 5FD8"
//! ```
//! Arrows mean "is turned into by". The byte layouts and the vectors in
//! `protocol/fixtures/nessa-cloud-devices-vectors.json` are frozen: the
//! Worker, nessa-cloud and the iPhone implement the same bytes
//! (`nessa-cloud/docs/device-directory-spec.md`, sections 1 and 2).
//! `tests/nessa_cloud_vectors.rs` holds every function here to them.
//!
//! Nothing here reads the network, the clock or a key store: callers pass
//! the time and the keys in.
pub mod defaults;
pub mod devices;
pub mod fingerprint;
mod hex;
mod signature;
pub mod tokens;

pub use hex::{decode_hex_32, decode_hex_64, encode_hex};
pub use signature::verify_ed25519;
