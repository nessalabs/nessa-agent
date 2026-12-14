use super::*;
use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::Arc;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TerminalUnavailable {
    NotBuiltWithTerminals,
    UnsupportedPlatform,
    HelperMissing { expected: Option<PathBuf> },
    SocketPathTooLong { length: usize, limit: usize },
    DirectoryCreationFailed { directory: PathBuf },
}

impl TerminalUnavailable {
    pub fn reason(&self) -> &'static str {
        match self {
            Self::NotBuiltWithTerminals => "not built with terminals",
            Self::UnsupportedPlatform => "terminals are not supported on this platform",
            Self::HelperMissing { .. } => "terminal helper is missing",
            Self::SocketPathTooLong { .. } => "terminal helper socket path is too long",
            Self::DirectoryCreationFailed { .. } => {
                "terminal helper directory could not be created"
            }
        }
    }
}

impl fmt::Display for TerminalUnavailable {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::HelperMissing {
                expected: Some(path),
            } => write!(f, "{} ({})", self.reason(), path.display()),
            Self::SocketPathTooLong { length, limit } => {
                write!(f, "{} ({length} > {limit} bytes)", self.reason())
            }
            Self::DirectoryCreationFailed { directory } => {
                write!(f, "{} ({})", self.reason(), directory.display())
            }
            Self::NotBuiltWithTerminals
            | Self::UnsupportedPlatform
            | Self::HelperMissing { expected: None } => f.write_str(self.reason()),
        }
    }
}

pub fn prepared_engine(
    namespace: &Path,
    helper: Option<PathBuf>,
) -> Result<Arc<dyn TerminalEngine>, TerminalUnavailable> {
    #[cfg(all(unix, feature = "terminals"))]
    {
        let Some(helper) = helper else {
            return Err(TerminalUnavailable::HelperMissing { expected: None });
        };
        if !helper.is_file() {
            return Err(TerminalUnavailable::HelperMissing {
                expected: Some(helper),
            });
        }
        let directory = namespace.join("terminals");
        let socket = directory.join("helper.sock");
        let length = socket.as_os_str().len();
        if length > MAX_SOCKET_PATH {
            return Err(TerminalUnavailable::SocketPathTooLong {
                length,
                limit: MAX_SOCKET_PATH,
            });
        }
        if std::fs::create_dir_all(&directory).is_err() {
            return Err(TerminalUnavailable::DirectoryCreationFailed { directory });
        }
        Ok(SupervisedEngine::spawn_kept(socket, helper))
    }
    #[cfg(all(unix, not(feature = "terminals")))]
    {
        let _ = (namespace, helper);
        Err(TerminalUnavailable::NotBuiltWithTerminals)
    }
    #[cfg(not(unix))]
    {
        let _ = (namespace, helper);
        Err(TerminalUnavailable::UnsupportedPlatform)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(all(unix, not(feature = "terminals")))]
    #[test]
    fn reports_not_built_with_terminals_without_feature() {
        let dir = tempfile::tempdir().unwrap();
        let err = prepared_engine(dir.path(), None).err().unwrap();
        assert_eq!(err, TerminalUnavailable::NotBuiltWithTerminals);
        assert_eq!(err.reason(), "not built with terminals");
        assert_eq!(err.to_string(), "not built with terminals");
    }

    #[cfg(all(unix, feature = "terminals"))]
    #[test]
    fn reports_each_unprepared_reason_with_terminals_feature() {
        let dir = tempfile::tempdir().unwrap();

        let err = prepared_engine(dir.path(), None).err().unwrap();
        assert_eq!(err, TerminalUnavailable::HelperMissing { expected: None });
        assert_eq!(err.reason(), "terminal helper is missing");

        let missing = dir.path().join("nessa-terminal-helper");
        let err = prepared_engine(dir.path(), Some(missing.clone()))
            .err()
            .unwrap();
        assert_eq!(
            err,
            TerminalUnavailable::HelperMissing {
                expected: Some(missing.clone())
            }
        );
        assert_eq!(err.reason(), "terminal helper is missing");
        assert!(err.to_string().contains(&missing.display().to_string()));

        let helper = dir.path().join("helper-file");
        std::fs::write(&helper, b"stub").unwrap();
        let long_namespace = PathBuf::from(format!("/{}", "a".repeat(MAX_SOCKET_PATH + 1)));
        let err = prepared_engine(&long_namespace, Some(helper.clone()))
            .err()
            .unwrap();
        assert!(matches!(
            err,
            TerminalUnavailable::SocketPathTooLong {
                limit: MAX_SOCKET_PATH,
                ..
            }
        ));
        assert_eq!(err.reason(), "terminal helper socket path is too long");

        let blocked = dir.path().join("blocked");
        std::fs::create_dir_all(&blocked).unwrap();
        std::fs::write(blocked.join("terminals"), b"not-a-dir").unwrap();
        let err = prepared_engine(&blocked, Some(helper)).err().unwrap();
        assert_eq!(
            err,
            TerminalUnavailable::DirectoryCreationFailed {
                directory: blocked.join("terminals")
            }
        );
        assert_eq!(
            err.reason(),
            "terminal helper directory could not be created"
        );
    }

    #[cfg(not(unix))]
    #[test]
    fn reports_unsupported_platform_off_unix() {
        let dir = tempfile::tempdir().unwrap();
        let err = prepared_engine(dir.path(), None).err().unwrap();
        assert_eq!(err, TerminalUnavailable::UnsupportedPlatform);
        assert_eq!(err.reason(), "terminals are not supported on this platform");
    }
}
