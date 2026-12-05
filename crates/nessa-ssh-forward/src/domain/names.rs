use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};

pub const MAX_SOCKET_PATH: usize = 103;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OwnerKind {
    App,
    Cli,
}

impl OwnerKind {
    fn label(self) -> &'static str {
        match self {
            Self::App => "app",
            Self::Cli => "cli",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ForwardNames {
    pub control: PathBuf,
    pub local: PathBuf,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NamesTooLong {
    pub path: PathBuf,
}

impl std::fmt::Display for NamesTooLong {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            formatter,
            "{} is longer than the {MAX_SOCKET_PATH} bytes a socket path may be",
            self.path.display()
        )
    }
}

impl std::error::Error for NamesTooLong {}

impl ForwardNames {
    pub fn new(
        dir: &Path,
        owner: OwnerKind,
        pid: u32,
        forward: u64,
        gateway: &str,
        generation: u64,
    ) -> Result<Self, NamesTooLong> {
        let mut hasher = Sha256::new();
        for part in [
            owner.label(),
            &pid.to_string(),
            &forward.to_string(),
            gateway,
            &generation.to_string(),
        ] {
            hasher.update((part.len() as u64).to_be_bytes());
            hasher.update(part.as_bytes());
        }
        let digest = hex::encode(&hasher.finalize()[..8]);
        let names = Self {
            control: dir.join(format!("c{digest}")),
            local: dir.join(format!("l{digest}")),
        };
        for path in [&names.control, &names.local] {
            if path.as_os_str().len() > MAX_SOCKET_PATH {
                return Err(NamesTooLong { path: path.clone() });
            }
        }
        Ok(names)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_differ_by_each_part_and_stay_short() {
        let dir = Path::new("/Users/someone/.nessa/s");
        let base = ForwardNames::new(dir, OwnerKind::Cli, 10, 0, "g1", 1).unwrap();
        for other in [
            ForwardNames::new(dir, OwnerKind::App, 10, 0, "g1", 1).unwrap(),
            ForwardNames::new(dir, OwnerKind::Cli, 11, 0, "g1", 1).unwrap(),
            ForwardNames::new(dir, OwnerKind::Cli, 10, 0, "g2", 1).unwrap(),
            ForwardNames::new(dir, OwnerKind::Cli, 10, 0, "g1", 2).unwrap(),
            ForwardNames::new(dir, OwnerKind::Cli, 10, 1, "g1", 1).unwrap(),
        ] {
            assert_ne!(other.control, base.control);
            assert_ne!(other.local, base.local);
        }
        assert_ne!(base.control, base.local);
        assert_eq!(
            ForwardNames::new(dir, OwnerKind::Cli, 10, 0, "g1", 1).unwrap(),
            base
        );
        let long = ForwardNames::new(dir, OwnerKind::Cli, 10, 0, &"g".repeat(500), 1).unwrap();
        assert!(long.local.as_os_str().len() < 60);
    }

    #[test]
    fn a_directory_too_deep_for_a_socket_is_refused() {
        let deep = PathBuf::from(format!("/{}", "d".repeat(100)));
        assert!(ForwardNames::new(&deep, OwnerKind::Cli, 1, 0, "g", 1).is_err());
    }
}
