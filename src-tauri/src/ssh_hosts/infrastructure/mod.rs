#[cfg(unix)]
mod process;
#[cfg(not(unix))]
mod unsupported;

#[cfg(unix)]
pub use process::{SshHosts, SshPlace};
#[cfg(not(unix))]
pub use unsupported::SshHosts;
