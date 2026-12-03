//! The real adapters behind `nessa host`'s ports.
mod browser;
mod bundles;
mod ready;
mod registry;
mod run_lock;
mod ssh_hosts;
mod ssh_link;
mod waits;

pub use browser::SystemBrowser;
pub use bundles::{FileBundle, ReleaseBundle};
pub use ready::ProductReady;
pub use registry::{client_key, LaptopRegistry, UnreachableRegistry};
pub use run_lock::HostRunLock;
pub use ssh_hosts::ConfigSshHosts;
pub use ssh_link::{quoted, SshHostLink};
pub use waits::ClockWaits;
