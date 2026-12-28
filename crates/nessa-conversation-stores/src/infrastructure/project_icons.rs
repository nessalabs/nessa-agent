use crate::domain::{
    looks_like_picture, walks_into, IconCandidate, MAX_ICON_DEPTH, MAX_ICON_ENTRIES,
    MAX_ICON_FILE_BYTES,
};
use std::collections::VecDeque;
use std::io::Read;
use std::path::{Path, PathBuf};

pub(super) fn candidates(index: usize, root: &Path) -> Vec<IconCandidate> {
    let mut found = Vec::new();
    let mut visited = 0usize;
    let mut queue: VecDeque<(PathBuf, String, usize)> = VecDeque::new();
    queue.push_back((root.to_path_buf(), String::new(), 0));
    while let Some((folder, prefix, depth)) = queue.pop_front() {
        let Ok(entries) = std::fs::read_dir(&folder) else {
            continue;
        };
        for entry in entries.flatten() {
            visited += 1;
            if visited > MAX_ICON_ENTRIES {
                return found;
            }
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            let Some(name) = entry.file_name().to_str().map(str::to_owned) else {
                continue;
            };
            let relative = if prefix.is_empty() {
                name.clone()
            } else {
                format!("{prefix}/{name}")
            };
            if kind.is_dir() {
                if depth + 1 < MAX_ICON_DEPTH && walks_into(&name) {
                    queue.push_back((entry.path(), relative, depth + 1));
                }
            } else if kind.is_file() && looks_like_picture(&name) {
                let Ok(metadata) = entry.metadata() else {
                    continue;
                };
                found.push(IconCandidate {
                    root: index,
                    relative,
                    bytes: metadata.len(),
                });
            }
        }
    }
    found
}

pub(super) fn file_candidate(index: usize, file: &Path, bytes: u64) -> Option<IconCandidate> {
    let name = file.file_name()?.to_str()?;
    looks_like_picture(name).then(|| IconCandidate {
        root: index,
        relative: name.to_owned(),
        bytes,
    })
}

pub(super) fn read_file(file: &Path, relative: &str) -> Option<Vec<u8>> {
    let name = file.file_name()?.to_str()?;
    if relative != name || !looks_like_picture(name) {
        return None;
    }
    read_picture(file)
}

pub(super) fn read(root: &Path, relative: &str) -> Option<Vec<u8>> {
    if relative
        .split('/')
        .any(|part| part.is_empty() || part == "." || part == "..")
    {
        return None;
    }
    let root = dunce::canonicalize(root).ok()?;
    let path = dunce::canonicalize(root.join(relative)).ok()?;
    if !path.starts_with(&root) {
        return None;
    }
    read_picture(&path)
}

fn read_picture(path: &Path) -> Option<Vec<u8>> {
    if !std::fs::symlink_metadata(path).ok()?.is_file() {
        return None;
    }
    let file = open_without_waiting(path)?;
    if !file.metadata().ok()?.is_file() {
        return None;
    }
    let mut bytes = Vec::new();
    file.take(MAX_ICON_FILE_BYTES + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    if bytes.is_empty() || bytes.len() as u64 > MAX_ICON_FILE_BYTES {
        return None;
    }
    Some(bytes)
}

#[cfg(unix)]
fn open_without_waiting(path: &Path) -> Option<std::fs::File> {
    use std::os::unix::fs::OpenOptionsExt;
    std::fs::OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NONBLOCK)
        .open(path)
        .ok()
}

#[cfg(not(unix))]
fn open_without_waiting(path: &Path) -> Option<std::fs::File> {
    std::fs::File::open(path).ok()
}

#[cfg(feature = "own-tests")]
#[cfg(test)]
mod tests {
    use super::*;

    fn write(root: &Path, relative: &str, bytes: &[u8]) {
        let path = root.join(relative);
        std::fs::create_dir_all(path.parent().expect("a parent")).expect("folders");
        std::fs::write(path, bytes).expect("a file");
    }

    #[test]
    fn lists_pictures_but_not_under_dependencies_or_hidden_folders() {
        let root = tempfile::tempdir().expect("a folder");
        write(root.path(), "public/favicon.svg", b"<svg/>");
        write(root.path(), "node_modules/pkg/icon.png", b"x");
        write(root.path(), ".cache/logo.png", b"x");
        write(root.path(), ".github/logo.png", b"x");
        write(root.path(), "README.md", b"x");
        let mut found: Vec<String> = candidates(0, root.path())
            .into_iter()
            .map(|candidate| candidate.relative)
            .collect();
        found.sort();
        assert_eq!(found, [".github/logo.png", "public/favicon.svg"]);
    }

    #[test]
    fn a_picture_named_as_a_resource_is_its_own_candidate_and_nothing_beside_it() {
        let root = tempfile::tempdir().expect("a folder");
        write(root.path(), "logo.png", b"logo");
        write(root.path(), "secret.png", b"beside");
        write(root.path(), "notes.txt", b"x");
        let logo = root.path().join("logo.png");
        let found = file_candidate(2, &logo, 4).expect("a candidate");
        assert_eq!((found.root, found.relative.as_str()), (2, "logo.png"));
        assert!(file_candidate(0, &root.path().join("notes.txt"), 1).is_none());
        assert_eq!(read_file(&logo, "logo.png").as_deref(), Some(&b"logo"[..]));
        assert_eq!(read_file(&logo, "secret.png"), None);
        assert_eq!(read_file(&logo, "../secret.png"), None);
    }

    #[test]
    fn reads_only_inside_the_root() {
        let root = tempfile::tempdir().expect("a folder");
        let outside = tempfile::tempdir().expect("another folder");
        write(root.path(), "icon.png", b"inside");
        write(outside.path(), "secret.png", b"outside");
        assert_eq!(
            read(root.path(), "icon.png").as_deref(),
            Some(&b"inside"[..])
        );
        assert_eq!(read(root.path(), "../secret.png"), None);
        assert_eq!(read(root.path(), "missing.png"), None);
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(
                outside.path().join("secret.png"),
                root.path().join("link.png"),
            )
            .expect("a link");
            assert_eq!(read(root.path(), "link.png"), None);
        }
    }

    #[cfg(unix)]
    #[test]
    fn never_waits_on_a_pipe_named_like_a_picture() {
        let root = tempfile::tempdir().expect("a folder");
        let pipe = std::ffi::CString::new(root.path().join("icon.png").to_str().expect("a path"))
            .expect("a c path");
        assert_eq!(unsafe { libc::mkfifo(pipe.as_ptr(), 0o600) }, 0);
        assert_eq!(read(root.path(), "icon.png"), None);
        assert!(open_without_waiting(&root.path().join("icon.png")).is_some());
    }
}
