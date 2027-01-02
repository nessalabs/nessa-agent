//! Where the desktop and the local gateway meet.
//!
//! ```text
//! gateway ── Unix socket ──▶ desktop
//!            bridge.token     (same uid, mode 0600)
//! ```
//!
//! The directory lies in the gateway's own data folder, so each Nessa on this
//! computer has its own. A path outside it is not this bridge.

use std::path::{Path, PathBuf};

/// The private directory in `namespace`, the gateway's data folder.
pub fn bridge_directory(namespace: &Path) -> PathBuf {
    namespace.join("browser")
}

/// The socket the desktop listens on.
pub fn bridge_socket(directory: &Path) -> PathBuf {
    directory.join("bridge.sock")
}

/// The hello token, beside the socket.
pub fn bridge_token(directory: &Path) -> PathBuf {
    directory.join("bridge.token")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spec_browser_043_each_data_folder_has_its_own_socket_and_token() {
        let installed = bridge_directory(Path::new("/home/me/.nessa"));
        let development = bridge_directory(Path::new("/home/me/.nessa/dev"));
        assert_eq!(
            bridge_socket(&installed),
            Path::new("/home/me/.nessa/browser/bridge.sock")
        );
        assert_ne!(bridge_socket(&installed), bridge_socket(&development));
        assert_ne!(bridge_token(&installed), bridge_token(&development));
    }
}
