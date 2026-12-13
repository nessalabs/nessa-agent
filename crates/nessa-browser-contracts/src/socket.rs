//! Where the desktop and the local gateway meet.
//!
//! ```text
//! gateway ── Unix socket ──▶ desktop
//!            bridge.token     (same uid, mode 0600)
//! ```
//!
//! The directory is private to the user. A path outside it is not this bridge.

use std::path::PathBuf;

/// The private directory for user `uid`.
pub fn bridge_directory(uid: u32) -> PathBuf {
    let base = std::env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .unwrap_or_else(|| PathBuf::from("/tmp"));
    base.join(format!("nessa-browser-{uid}"))
}

/// The socket the desktop listens on.
pub fn bridge_socket(uid: u32) -> PathBuf {
    bridge_directory(uid).join("bridge.sock")
}

/// The hello token, beside the socket.
pub fn bridge_token(uid: u32) -> PathBuf {
    bridge_directory(uid).join("bridge.token")
}
