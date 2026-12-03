use fs2::FileExt;
use std::fs::{File, OpenOptions};
use std::path::{Path, PathBuf};

#[derive(Debug)]
pub enum NamespaceLockError {
    InUse(PathBuf),
    Missing(PathBuf),
    Io(PathBuf, std::io::Error),
}

impl std::fmt::Display for NamespaceLockError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InUse(path) => write!(
                formatter,
                "namespace_in_use: another gateway or nessa service step holds {}",
                path.display()
            ),
            Self::Missing(path) => write!(formatter, "namespace {} does not exist", path.display()),
            Self::Io(path, error) => write!(formatter, "{}: {error}", path.display()),
        }
    }
}

impl std::error::Error for NamespaceLockError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MissingNamespace {
    Create,
    Refuse,
}

#[derive(Debug)]
pub struct NamespaceLock {
    _file: File,
    path: PathBuf,
}

impl NamespaceLock {
    pub fn acquire(
        namespace: &Path,
        missing: MissingNamespace,
    ) -> Result<Self, NamespaceLockError> {
        if !namespace.is_dir() {
            match missing {
                MissingNamespace::Refuse => {
                    return Err(NamespaceLockError::Missing(namespace.to_path_buf()))
                }
                MissingNamespace::Create => private_directory(namespace)
                    .map_err(|error| NamespaceLockError::Io(namespace.to_path_buf(), error))?,
            }
        }
        let path = super::paths::gateway_lock(namespace);
        let file = open_lock(&path).map_err(|error| NamespaceLockError::Io(path.clone(), error))?;
        match file.try_lock_exclusive() {
            Ok(()) => Ok(Self { _file: file, path }),
            Err(error) if error.raw_os_error() == fs2::lock_contended_error().raw_os_error() => {
                Err(NamespaceLockError::InUse(path))
            }
            Err(error) => Err(NamespaceLockError::Io(path, error)),
        }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
}

fn open_lock(path: &Path) -> std::io::Result<File> {
    let mut options = OpenOptions::new();
    options.read(true).write(true).create(true).truncate(false);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    options.open(path)
}

fn private_directory(path: &Path) -> std::io::Result<()> {
    let mut builder = std::fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    builder.create(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_second_holder_is_refused_until_the_first_lets_go() {
        let root = tempfile::tempdir().unwrap();
        let namespace = root.path().join("ns");
        let first = NamespaceLock::acquire(&namespace, MissingNamespace::Create).unwrap();
        assert!(matches!(
            NamespaceLock::acquire(&namespace, MissingNamespace::Create),
            Err(NamespaceLockError::InUse(_))
        ));
        drop(first);
        NamespaceLock::acquire(&namespace, MissingNamespace::Refuse).unwrap();
    }

    #[test]
    fn a_missing_namespace_is_refused_when_the_caller_may_not_make_it() {
        let root = tempfile::tempdir().unwrap();
        let namespace = root.path().join("absent");
        assert!(matches!(
            NamespaceLock::acquire(&namespace, MissingNamespace::Refuse),
            Err(NamespaceLockError::Missing(_))
        ));
        assert!(!namespace.exists());
    }

    #[cfg(unix)]
    #[test]
    fn the_lock_follows_the_directory_when_it_is_renamed() {
        let root = tempfile::tempdir().unwrap();
        let namespace = root.path().join("ns");
        let held = NamespaceLock::acquire(&namespace, MissingNamespace::Create).unwrap();
        std::fs::rename(&namespace, root.path().join("aside")).unwrap();
        assert!(matches!(
            NamespaceLock::acquire(&namespace, MissingNamespace::Refuse),
            Err(NamespaceLockError::Missing(_))
        ));
        drop(held);
    }

    #[cfg(windows)]
    #[test]
    fn a_held_namespace_cannot_be_renamed_away() {
        let root = tempfile::tempdir().unwrap();
        let namespace = root.path().join("ns");
        let held = NamespaceLock::acquire(&namespace, MissingNamespace::Create).unwrap();
        assert!(std::fs::rename(&namespace, root.path().join("aside")).is_err());
        assert!(namespace.is_dir());
        drop(held);
    }
}
