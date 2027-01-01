#[cfg(any(target_os = "linux", test))]
mod by_proc;
#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
pub(crate) use linux::seen;

#[cfg(any(target_os = "macos", test))]
mod by_lsof;
#[cfg(any(target_os = "macos", test))]
mod lsof;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
pub(crate) use macos::seen;

#[cfg(not(any(target_os = "linux", target_os = "macos")))]
mod nowhere;
#[cfg(not(any(target_os = "linux", target_os = "macos")))]
pub(crate) use nowhere::seen;
