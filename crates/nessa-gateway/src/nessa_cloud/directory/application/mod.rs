//! ```text
//! NessaCloudDirectory --> DirectoryStore, DevicesControlClient, NativeRecordSigner
//! NessaCloudDirectory --> NessaCloudConnections (current connection), CloudAudit
//! NessaCloudDirectory <-- CloudConnectionWatcher, CloudDeparture (sign-out)
//! ```
mod directory;
mod ports;

pub use directory::{DirectoryInputs, NessaCloudDirectory, REMOVE_ATTEMPTS, REMOVE_DEADLINE};
pub use ports::{DevicesControlClient, DevicesError, DirectoryStore, NativeRecordSigner};
