#[cfg(not(any(target_os = "macos", target_os = "linux")))]
mod elsewhere;
#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
mod system;

pub use system::{content_types, ContentTypes};
