//! This gateway's own record in its Nessa Cloud account's device directory.
//!
//! ```text
//! NessaCloudConnections::disconnect --> CloudDeparture (NessaCloudDirectory::remove, before the vault entry is deleted)
//! NessaCloudDirectory --> domain (next seq, whether to PUT, DirectoryState)
//!                     --> DirectoryStore (vault entry `nessa-cloud.directory`)
//!                     --> DevicesControlClient (SignedDevicesHttpClient, signed by A_m)
//!                     --> NativeRecordSigner (the native identity K, from composition)
//!                     --> MachineName, CloudAudit, Clock
//! ```
//! Arrows point from a use case to the ports it owns. Every request first
//! needs a stored connection: signed out, the directory sends nothing.
pub mod application;
pub mod domain;
pub mod infrastructure;
