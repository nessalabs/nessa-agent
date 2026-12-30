//! Where a review's target paths really are on this machine.
//!
//! A read or a search is auto-allowed by its deadline only when every target
//! path resolves inside the session workspace. Resolving a path reads the
//! filesystem, so it is reached through [`WorkspacePaths`]. Composition
//! supplies [`FilesystemPaths`] through `AcpConfig::workspace_paths`; a test
//! supplies one that answers without a disk, or one that never answers, to
//! check what a slow or missing filesystem means for a review.
#![deny(missing_docs)]

use std::io::ErrorKind;
use std::path::{Path, PathBuf};

/// Resolves a path to the one it names after links and `..` are followed.
///
/// The ACP worker calls this off its own task and stops waiting after a short
/// bound, so an implementation may block. `None` means the path did not
/// resolve: it is missing, unreadable, or the filesystem refused.
pub trait WorkspacePaths: Send + Sync {
    /// The canonical form of `path`, or `None` when it does not resolve.
    fn resolve(&self, path: &Path) -> Option<PathBuf>;

    /// Where `path` is, or would be once something creates it. `None` when a
    /// link on the way leads nowhere, or a part of it could not be read.
    fn place(&self, path: &Path) -> Option<PathBuf> {
        self.resolve(path)
    }
}

/// A function is a resolver: what a test that needs one answer writes.
impl<F> WorkspacePaths for F
where
    F: Fn(&Path) -> Option<PathBuf> + Send + Sync,
{
    fn resolve(&self, path: &Path) -> Option<PathBuf> {
        self(path)
    }
}

/// Resolves nothing. A workspace on another host cannot be resolved on this
/// machine: a local file at the same path is not the host's file. Every read
/// there is the deny class until a host supplies its own resolver.
#[derive(Clone, Copy, Debug, Default)]
pub struct UnresolvedPaths;

impl WorkspacePaths for UnresolvedPaths {
    fn resolve(&self, _path: &Path) -> Option<PathBuf> {
        None
    }
}

/// This machine's filesystem, through [`std::fs::canonicalize`].
#[derive(Clone, Copy, Debug, Default)]
pub struct FilesystemPaths;

impl WorkspacePaths for FilesystemPaths {
    fn resolve(&self, path: &Path) -> Option<PathBuf> {
        path.canonicalize().ok()
    }

    fn place(&self, path: &Path) -> Option<PathBuf> {
        let path: PathBuf = path.components().collect();
        let mut missing = Vec::new();
        let mut here = path.as_path();
        loop {
            match here.symlink_metadata() {
                Ok(_) => break,
                Err(error) if error.kind() == ErrorKind::NotFound => {
                    missing.push(here.file_name()?);
                    here = here.parent()?;
                }
                Err(_) => return None,
            }
        }
        let mut place = self.resolve(here)?;
        place.extend(missing.into_iter().rev());
        Some(place)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_that_is_not_there_yet_has_a_place() {
        let root = tempfile::tempdir().unwrap();
        let real = root.path().canonicalize().unwrap();
        let place = |path: &str| FilesystemPaths.place(&root.path().join(path));
        std::fs::create_dir(root.path().join("notes")).unwrap();
        assert_eq!(place("notes"), Some(real.join("notes")));
        assert_eq!(place("notes/new.md"), Some(real.join("notes/new.md")));
        assert_eq!(place("a/b/new.md"), Some(real.join("a/b/new.md")));
        assert_eq!(place("missing/../new.md"), None);
        assert_eq!(UnresolvedPaths.place(root.path()), None);
        #[cfg(unix)]
        {
            let link = |to: &str, from: &str| {
                std::os::unix::fs::symlink(root.path().join(to), root.path().join(from)).unwrap();
            };
            link("notes", "linked");
            link("nowhere", "broken");
            assert_eq!(place("linked/new.md"), Some(real.join("notes/new.md")));
            for broken in ["broken", "broken/", "broken/.", "broken/./"] {
                assert_eq!(place(broken), None, "{broken}");
            }
            assert_eq!(place("broken/new.md"), None);
        }
    }

    #[test]
    fn the_filesystem_resolves_what_exists_and_nothing_else() {
        let root = tempfile::tempdir().unwrap();
        let canonical_root = root.path().canonicalize().unwrap();
        assert_eq!(
            FilesystemPaths.resolve(&root.path().join(".")),
            Some(canonical_root)
        );
        assert_eq!(FilesystemPaths.resolve(&root.path().join("missing")), None);
        assert_eq!(UnresolvedPaths.resolve(root.path()), None);
    }
}
