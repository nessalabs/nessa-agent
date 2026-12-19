use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use crate::app_link::infrastructure::socket::MAX_LINE;
use crate::app_link::{Build, LinkFile, LinkFiles};

pub struct DiskLinkFiles {
    path: Option<PathBuf>,
}

impl DiskLinkFiles {
    pub fn new(path: Option<PathBuf>) -> Self {
        Self { path }
    }

    fn path(&self) -> io::Result<&Path> {
        self.path.as_deref().ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::NotFound,
                "there is no folder for the link between Nessa and Nessa Panel",
            )
        })
    }
}

impl LinkFiles for DiskLinkFiles {
    fn has_folder(&self) -> bool {
        self.path.is_some()
    }

    fn read(&self) -> io::Result<LinkFile> {
        read_link_file(self.path()?)
    }

    fn publish(&self, link: &LinkFile) -> io::Result<()> {
        write_link_file(self.path()?, link)
    }

    fn withdraw(&self, ours: &LinkFile) {
        let Ok(path) = self.path() else {
            return;
        };
        if read_link_file(path).is_ok_and(|current| current == *ours) {
            let _ = std::fs::remove_file(path);
        }
    }

    fn build_of(&self, executable: &Path) -> io::Result<Build> {
        build_of(executable)
    }
}

fn write_link_file(path: &Path, link: &LinkFile) -> io::Result<()> {
    let parent = path
        .parent()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "link file has no parent"))?;
    nessa_local_storage::create_directory(parent)?;
    let mut temporary = nessa_local_storage::PrivateTempFile::new_in(parent)?;
    temporary
        .as_file_mut()
        .write_all(&serde_json::to_vec(link).map_err(io::Error::other)?)?;
    temporary.as_file_mut().flush()?;
    temporary.persist(path)
}

fn read_link_file(path: &Path) -> io::Result<LinkFile> {
    let mut file = nessa_local_storage::open(path, nessa_local_storage::OpenMode::Read)?;
    let mut raw = Vec::new();
    std::io::Read::read_to_end(&mut std::io::Read::take(&mut file, MAX_LINE), &mut raw)?;
    serde_json::from_slice(&raw).map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))
}

fn build_of(executable: &Path) -> io::Result<Build> {
    let metadata = std::fs::metadata(executable)?;
    let modified = metadata
        .modified()?
        .duration_since(UNIX_EPOCH)
        .map_err(io::Error::other)?;
    Ok(Build {
        length: metadata.len(),
        modified_seconds: modified.as_secs(),
        modified_nanos: modified.subsec_nanos(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app_link::infrastructure::socket::new_token;

    #[test]
    fn the_link_file_reads_back_and_is_private() {
        let root = tempfile::tempdir().unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(root.path(), std::fs::Permissions::from_mode(0o700)).unwrap();
        }
        let path = root.path().join("panel-link.json");
        let link = LinkFile {
            port: 4242,
            token: new_token().unwrap(),
        };
        write_link_file(&path, &link).unwrap();
        assert_eq!(read_link_file(&path).unwrap(), link);
        assert_eq!(link.token.len(), 64);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&path).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode, 0o600);
        }
    }

    #[test]
    fn a_rebuilt_executable_is_another_build() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("nessa-panel");
        std::fs::write(&path, b"one").unwrap();
        let first = build_of(&path).unwrap();
        std::fs::write(&path, b"second").unwrap();
        assert_ne!(build_of(&path).unwrap(), first);
    }

    #[test]
    fn withdrawing_leaves_a_link_file_that_is_not_ours() {
        let root = tempfile::tempdir().unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(root.path(), std::fs::Permissions::from_mode(0o700)).unwrap();
        }
        let files = DiskLinkFiles::new(Some(root.path().join("panel-link.json")));
        let ours = LinkFile {
            port: 1,
            token: "ours".to_owned(),
        };
        let theirs = LinkFile {
            port: 2,
            token: "theirs".to_owned(),
        };
        files.publish(&theirs).unwrap();
        files.withdraw(&ours);
        assert_eq!(files.read().unwrap(), theirs);
        files.publish(&ours).unwrap();
        files.withdraw(&ours);
        assert!(files.read().is_err());
    }

    #[test]
    fn without_a_folder_nothing_is_read_or_written() {
        let files = DiskLinkFiles::new(None);
        assert!(!files.has_folder());
        assert!(files.read().is_err());
        assert!(files
            .publish(&LinkFile {
                port: 1,
                token: String::new()
            })
            .is_err());
    }
}
