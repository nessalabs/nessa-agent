//! The machine's own name: the host name on Unix, `COMPUTERNAME` on Windows.
use crate::application::MachineName;

/// This machine's name as the operating system reports it, for what a phone
/// lists. `None` when it cannot be read; callers name the gateway instead.
#[derive(Clone, Copy, Debug, Default)]
pub struct HostMachineName;

impl MachineName for HostMachineName {
    fn machine_name(&self) -> Option<String> {
        #[cfg(unix)]
        {
            let mut buffer = [0u8; 256];
            // SAFETY: the buffer is valid for its whole length, and gethostname
            // writes at most that many bytes.
            let read = unsafe { libc::gethostname(buffer.as_mut_ptr().cast(), buffer.len()) };
            if read != 0 {
                return None;
            }
            let end = buffer
                .iter()
                .position(|byte| *byte == 0)
                .unwrap_or(buffer.len());
            let name = String::from_utf8_lossy(&buffer[..end]);
            let name = name.trim_end_matches(".local").trim();
            (!name.is_empty()).then(|| name.to_owned())
        }
        #[cfg(not(unix))]
        {
            std::env::var("COMPUTERNAME")
                .ok()
                .filter(|name| !name.is_empty())
        }
    }
}
