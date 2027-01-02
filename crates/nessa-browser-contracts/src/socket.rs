//! Where the desktop and the local gateway meet.
//!
//! ```text
//! gateway ── Unix socket ──▶ desktop
//!            bridge.token     (same uid, mode 0600)
//! ```
//!
//! Both names come from the gateway's own data folder, so each Nessa on this
//! computer has its own. The token lies in that folder. The socket lies under
//! `/tmp`, because a socket's path has a length limit that a data folder's
//! path can pass.

use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};

/// The socket the desktop of `namespace`, the gateway's data folder, listens on.
///
/// Two spellings that differ only in a trailing slash name the same socket.
pub fn bridge_socket(namespace: &Path, uid: u32) -> PathBuf {
    let namespace: PathBuf = namespace.components().collect();
    let digest = Sha256::digest(namespace.as_os_str().as_encoded_bytes());
    let name: String = digest[..8]
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    PathBuf::from(format!("/tmp/nessa-browser-{uid}")).join(format!("{name}.sock"))
}

/// The hello token, in the data folder itself.
pub fn bridge_token(namespace: &Path) -> PathBuf {
    namespace.join("browser").join("bridge.token")
}

#[cfg(test)]
mod tests {
    use super::*;

    const LONGEST_ON_MACOS: usize = 103;

    #[test]
    fn spec_browser_043_each_data_folder_has_its_own_socket_and_token() {
        let installed = Path::new("/home/me/.nessa");
        let development = Path::new("/home/me/.nessa/dev");
        assert_ne!(
            bridge_socket(installed, 501),
            bridge_socket(development, 501)
        );
        assert_ne!(bridge_token(installed), bridge_token(development));
        assert_eq!(
            bridge_socket(installed, 501),
            bridge_socket(Path::new("/home/me/.nessa/"), 501)
        );
    }

    #[test]
    fn spec_browser_043_a_long_data_folder_still_has_a_socket() {
        let long = Path::new("/home/me/.nessa/dev/instances").join("x".repeat(200));
        let socket = bridge_socket(&long, u32::MAX);
        assert!(socket.as_os_str().len() <= LONGEST_ON_MACOS);
    }
}
