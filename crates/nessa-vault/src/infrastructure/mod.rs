//! Private-file persistence, reviewed cryptographic primitives and metadata audit.
mod device_key;
mod encrypted_file;
mod file_tries;
mod layout;
mod recovery_key;
pub use device_key::{load_or_make, NoDeviceKeys};
pub use encrypted_file::{EncryptedFileVault, FilePublication, NativeFilePublication, OsEntropy};
pub use recovery_key::RecoveryKey;

mod audit;
pub use audit::FileAudit;
