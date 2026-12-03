use crate::host_install::application::StageFailure;
use sha2::{Digest, Sha256};
use std::io::Read;
use std::path::{Component, Path};

pub(super) fn sha256_file(path: &Path) -> std::io::Result<String> {
    let mut file = std::fs::File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0u8; 1 << 16];
    loop {
        let read = file.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Ok(hex::encode(hasher.finalize()))
}

fn bad(detail: impl Into<String>) -> StageFailure {
    StageFailure::BadBundle(detail.into())
}

fn inside(path: &Path) -> bool {
    !path.as_os_str().is_empty()
        && path
            .components()
            .all(|component| matches!(component, Component::Normal(_) | Component::CurDir))
}

fn link_stays_inside(entry: &Path, target: &Path) -> bool {
    if target.is_absolute() {
        return false;
    }
    let mut depth: i64 = entry
        .parent()
        .map(|parent| {
            parent
                .components()
                .filter(|component| matches!(component, Component::Normal(_)))
                .count() as i64
        })
        .unwrap_or(0);
    for component in target.components() {
        match component {
            Component::Normal(_) => depth += 1,
            Component::CurDir => {}
            Component::ParentDir => {
                depth -= 1;
                if depth < 0 {
                    return false;
                }
            }
            _ => return false,
        }
    }
    true
}

pub(super) fn unpack(archive: &Path, into: &Path) -> Result<(), StageFailure> {
    let file = std::fs::File::open(archive).map_err(|error| StageFailure::Io(error.into()))?;
    let decoder = ruzstd::decoding::StreamingDecoder::new(std::io::BufReader::new(file))
        .map_err(|error| bad(format!("not a zstd archive: {error}")))?;
    let mut tar = tar::Archive::new(decoder);
    tar.set_preserve_permissions(true);
    tar.set_overwrite(false);
    let entries = tar
        .entries()
        .map_err(|error| bad(format!("not a tar archive: {error}")))?;
    for entry in entries {
        let mut entry = entry.map_err(|error| bad(format!("unreadable entry: {error}")))?;
        let path = entry
            .path()
            .map_err(|error| bad(format!("unreadable path: {error}")))?
            .into_owned();
        if !inside(&path) {
            return Err(bad(format!("{} leaves the bundle", path.display())));
        }
        match entry.header().entry_type() {
            tar::EntryType::Regular | tar::EntryType::Directory => {}
            tar::EntryType::Symlink => {
                let target = entry
                    .link_name()
                    .map_err(|error| bad(format!("unreadable link: {error}")))?
                    .ok_or_else(|| bad("a link with no target"))?;
                if !link_stays_inside(&path, &target) {
                    return Err(bad(format!("{} links outside the bundle", path.display())));
                }
            }
            other => {
                return Err(bad(format!(
                    "{} is a {other:?}, which a bundle may not hold",
                    path.display()
                )))
            }
        }
        let unpacked = entry
            .unpack_in(into)
            .map_err(|error| bad(format!("{}: {error}", path.display())))?;
        if !unpacked {
            return Err(bad(format!("{} leaves the bundle", path.display())));
        }
    }
    let nessa = into.join("nessa");
    match std::fs::symlink_metadata(&nessa) {
        Ok(metadata) if metadata.is_file() => Ok(()),
        _ => Err(bad("the bundle has no nessa executable at its root")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links_may_point_only_within_the_tree() {
        assert!(link_stays_inside(Path::new("a/b"), Path::new("c")));
        assert!(link_stays_inside(Path::new("a/b"), Path::new("../c")));
        assert!(!link_stays_inside(Path::new("a/b"), Path::new("../../c")));
        assert!(!link_stays_inside(Path::new("b"), Path::new("/etc/passwd")));
        assert!(!inside(Path::new("../x")));
        assert!(!inside(Path::new("/x")));
        assert!(inside(Path::new("./x/y")));
    }
}
