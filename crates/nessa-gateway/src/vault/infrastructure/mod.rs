//! The computer's key store as the vault reads it, and the one-time legacy source.
mod device_key;
mod legacy_github;
pub use device_key::SecretDeviceKeys;
pub use legacy_github::LegacyGithubMigration;
