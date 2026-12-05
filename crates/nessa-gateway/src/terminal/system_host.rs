//! This machine's folders and login shell, for `terminal.open`.
use super::TerminalHost;
use std::path::{Path, PathBuf};

/// The real filesystem and account database.
pub struct SystemTerminalHost;

impl TerminalHost for SystemTerminalHost {
    /// The runtime opens the folder by its real path, one step at a time.
    fn folder(&self, folder: &Path) -> Option<PathBuf> {
        std::fs::canonicalize(folder)
            .ok()
            .filter(|folder| folder.is_dir())
    }

    fn login_shell(&self) -> PathBuf {
        login_shell()
    }
}

/// The person's login shell: theirs from the account database, then
/// `$SHELL`, then `/bin/sh`. A gateway started by launchd has no `$SHELL`.
fn login_shell() -> PathBuf {
    #[cfg(unix)]
    {
        // SAFETY: getpwuid returns a pointer into static storage or null;
        // it is read at once, on this thread, before any other call.
        let from_account = unsafe {
            let entry = libc::getpwuid(libc::getuid());
            if entry.is_null() || (*entry).pw_shell.is_null() {
                None
            } else {
                std::ffi::CStr::from_ptr((*entry).pw_shell)
                    .to_str()
                    .ok()
                    .map(PathBuf::from)
            }
        };
        if let Some(shell) = from_account.filter(|shell| shell.is_absolute() && shell.exists()) {
            return shell;
        }
    }
    std::env::var_os("SHELL")
        .map(PathBuf::from)
        .filter(|shell| shell.is_absolute() && shell.exists())
        .unwrap_or_else(|| PathBuf::from("/bin/sh"))
}

/// `HOME`, `USER`, `LOGNAME`, and `SHELL` from the account database.
/// `PATH` is absent: a login profile owns it.
#[cfg(all(unix, any(test, feature = "terminal-engine")))]
pub(crate) fn account_environment() -> Vec<(std::ffi::OsString, std::ffi::OsString)> {
    #[cfg(unix)]
    {
        // SAFETY: getpwuid returns static storage or null and is read at once, on this thread, before any other call.
        let fields = unsafe {
            let entry = libc::getpwuid(libc::getuid());
            if entry.is_null() {
                None
            } else {
                Some((
                    os_field((*entry).pw_dir),
                    os_field((*entry).pw_name),
                    os_field((*entry).pw_shell),
                ))
            }
        };
        if let Some((Some(home), Some(user), Some(shell))) = fields {
            return vec![
                (std::ffi::OsString::from("HOME"), home),
                (std::ffi::OsString::from("USER"), user.clone()),
                (std::ffi::OsString::from("LOGNAME"), user),
                (std::ffi::OsString::from("SHELL"), shell),
            ];
        }
    }
    Vec::new()
}

#[cfg(all(unix, any(test, feature = "terminal-engine")))]
fn os_field(pointer: *const libc::c_char) -> Option<std::ffi::OsString> {
    if pointer.is_null() {
        return None;
    }
    // SAFETY: `pointer` is a NUL-terminated field of the passwd entry just read.
    let bytes = unsafe { std::ffi::CStr::from_ptr(pointer) }.to_bytes();
    if bytes.is_empty() {
        return None;
    }
    use std::os::unix::ffi::OsStrExt;
    Some(std::ffi::OsStr::from_bytes(bytes).to_os_string())
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::ffi::OsString;

    #[test]
    fn the_child_environment_comes_from_the_account_and_leaves_path_to_the_profile() {
        let pairs = account_environment();
        let names: Vec<String> = pairs
            .iter()
            .map(|(name, _)| name.to_string_lossy().into_owned())
            .collect();
        assert_eq!(names, ["HOME", "USER", "LOGNAME", "SHELL"]);
        // SAFETY: getpwuid returns static storage or null and is read at once, on this thread, before any other call.
        let entry = unsafe { libc::getpwuid(libc::getuid()) };
        assert!(!entry.is_null());
        let home = os_field(unsafe { (*entry).pw_dir }).expect("home");
        let user = os_field(unsafe { (*entry).pw_name }).expect("user");
        let shell = os_field(unsafe { (*entry).pw_shell }).expect("shell");
        assert_eq!(pairs[0].1, home);
        assert_eq!(pairs[1].1, user);
        assert_eq!(pairs[2].1, user);
        assert_eq!(pairs[3].1, shell);
        assert!(pairs
            .iter()
            .all(|(name, _)| name != &OsString::from("PATH")));
        assert!(!home.is_empty());
    }
}
