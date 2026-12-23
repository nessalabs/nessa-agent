mod command;
#[cfg(target_os = "macos")]
mod keychain;
pub use command::{__cmd__person_key, __tauri_command_name_person_key, person_key};
#[cfg(target_os = "macos")]
pub use keychain::KeychainDocKeys;
