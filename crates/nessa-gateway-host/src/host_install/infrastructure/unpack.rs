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

use std::collections::VecDeque;
use std::ffi::OsString;

const MAX_SYMLINK_HOPS: usize = 40;

fn link_stays_inside(entry: &Path, target: &Path) -> bool {
    if target.as_os_str().is_empty() || target.is_absolute() {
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
    let mut seen_normal = false;
    for component in target.components() {
        match component {
            Component::Normal(_) => {
                seen_normal = true;
                depth += 1;
            }
            Component::CurDir => {}
            Component::ParentDir => {
                if seen_normal {
                    return false;
                }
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

enum Step {
    Parent,
    Normal(OsString),
}

fn push_path_steps_front(path: &Path, queue: &mut VecDeque<Step>) -> bool {
    let mut steps = Vec::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => steps.push(Step::Parent),
            Component::Normal(part) => steps.push(Step::Normal(part.to_os_string())),
            Component::RootDir | Component::Prefix(_) => return false,
        }
    }
    for step in steps.into_iter().rev() {
        queue.push_front(step);
    }
    true
}

fn symlink_resolves_inside(base: &Path, relative: &Path) -> bool {
    let Ok(base_canon) = std::fs::canonicalize(base) else {
        return false;
    };
    let mut queue = VecDeque::new();
    if !push_path_steps_front(relative, &mut queue) {
        return false;
    }
    let mut current = base_canon.clone();
    let mut hops = 0usize;
    while let Some(step) = queue.pop_front() {
        match step {
            Step::Parent => {
                if current == base_canon {
                    return false;
                }
                current.pop();
                if !current.starts_with(&base_canon) {
                    return false;
                }
            }
            Step::Normal(part) => {
                let next = current.join(part);
                match std::fs::symlink_metadata(&next) {
                    Ok(meta) if meta.file_type().is_symlink() => {
                        hops += 1;
                        if hops > MAX_SYMLINK_HOPS {
                            return false;
                        }
                        let Ok(target) = std::fs::read_link(&next) else {
                            return false;
                        };
                        if target.is_absolute() || !push_path_steps_front(&target, &mut queue) {
                            return false;
                        }
                    }
                    _ => current = next,
                }
            }
        }
    }
    current.starts_with(&base_canon)
}

const MAX_UNPACKED_BYTES: u64 = 2 * 1024 * 1024 * 1024;
const MAX_UNPACKED_ENTRIES: usize = 10_000;

struct LimitedReader<R> {
    inner: R,
    remaining: u64,
}

impl<R> LimitedReader<R> {
    fn new(inner: R, limit: u64) -> Self {
        Self {
            inner,
            remaining: limit,
        }
    }
}

impl<R: Read> Read for LimitedReader<R> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        if buf.is_empty() {
            return Ok(0);
        }
        let allowed = usize::try_from(self.remaining.saturating_add(1))
            .unwrap_or(usize::MAX)
            .min(buf.len());
        let read = self.inner.read(&mut buf[..allowed])?;
        if (read as u64) > self.remaining {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "decompressed bundle exceeds size limit",
            ));
        }
        self.remaining -= read as u64;
        Ok(read)
    }
}

pub(super) fn unpack(archive: &Path, into: &Path) -> Result<(), StageFailure> {
    unpack_with_limits(archive, into, MAX_UNPACKED_BYTES, MAX_UNPACKED_ENTRIES)
}

fn unpack_with_limits(
    archive: &Path,
    into: &Path,
    max_bytes: u64,
    max_entries: usize,
) -> Result<(), StageFailure> {
    let file = std::fs::File::open(archive).map_err(|error| StageFailure::Io(error.into()))?;
    let decoder = ruzstd::decoding::StreamingDecoder::new(std::io::BufReader::new(file))
        .map_err(|error| bad(format!("not a zstd archive: {error}")))?;
    let mut tar = tar::Archive::new(LimitedReader::new(decoder, max_bytes));
    tar.set_preserve_permissions(false);
    tar.set_overwrite(false);
    let entries = tar
        .entries()
        .map_err(|error| bad(format!("not a tar archive: {error}")))?;
    let mut entry_count = 0usize;
    let mut extracted_symlinks = Vec::new();
    for entry in entries {
        entry_count += 1;
        if entry_count > max_entries {
            return Err(bad("the bundle contains too many entries"));
        }
        let mut entry = entry.map_err(|error| bad(format!("unreadable entry: {error}")))?;
        let path = entry
            .path()
            .map_err(|error| bad(format!("unreadable path: {error}")))?
            .into_owned();
        if !inside(&path) {
            return Err(bad(format!("{} leaves the bundle", path.display())));
        }
        let entry_type = entry.header().entry_type();
        let header_mode = entry.header().mode().ok();
        match entry_type {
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
        if entry_type == tar::EntryType::Symlink {
            if !symlink_resolves_inside(into, &path) {
                let _ = std::fs::remove_file(into.join(&path));
                return Err(bad(format!("{} links outside the bundle", path.display())));
            }
            extracted_symlinks.push(path.clone());
        }
        #[cfg(unix)]
        if matches!(
            entry_type,
            tar::EntryType::Regular | tar::EntryType::Directory
        ) {
            if let Some(mode) = header_mode {
                use std::os::unix::fs::PermissionsExt;
                let dest = into.join(&path);
                let metadata = std::fs::symlink_metadata(&dest)
                    .map_err(|error| bad(format!("{}: {error}", path.display())))?;
                if !metadata.file_type().is_symlink() {
                    let safe_mode = match entry_type {
                        tar::EntryType::Directory => (mode & 0o0777) | 0o700,
                        _ => mode & 0o0777,
                    };
                    std::fs::set_permissions(&dest, std::fs::Permissions::from_mode(safe_mode))
                        .map_err(|error| bad(format!("{}: {error}", path.display())))?;
                }
            }
        }
    }
    for link in &extracted_symlinks {
        if !symlink_resolves_inside(into, link) {
            let _ = std::fs::remove_file(into.join(link));
            return Err(bad(format!("{} links outside the bundle", link.display())));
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
    use std::io::Write;

    fn write_zstd_tar(entries: &[(&str, u32, &[u8])]) -> tempfile::NamedTempFile {
        let mut tar_bytes = Vec::new();
        {
            let mut builder = tar::Builder::new(&mut tar_bytes);
            for (name, mode, body) in entries {
                let mut header = tar::Header::new_gnu();
                header.set_size(body.len() as u64);
                header.set_mode(*mode);
                header.set_cksum();
                builder.append_data(&mut header, *name, *body).unwrap();
            }
            builder.finish().unwrap();
        }
        let compressed = ruzstd::encoding::compress_to_vec(
            tar_bytes.as_slice(),
            ruzstd::encoding::CompressionLevel::Fastest,
        );
        let mut file = tempfile::NamedTempFile::new().unwrap();
        file.write_all(&compressed).unwrap();
        file.flush().unwrap();
        file
    }

    #[test]
    fn links_may_point_only_within_the_tree() {
        assert!(link_stays_inside(Path::new("a/b"), Path::new("c")));
        assert!(link_stays_inside(Path::new("a/b"), Path::new("../c")));
        assert!(!link_stays_inside(Path::new("a/b"), Path::new("../../c")));
        assert!(!link_stays_inside(Path::new("b"), Path::new("/etc/passwd")));
        assert!(!link_stays_inside(
            Path::new("s2"),
            Path::new("a/b/c/s1/../../../../etc/passwd")
        ));
        assert!(!inside(Path::new("../x")));
        assert!(!inside(Path::new("/x")));
        assert!(inside(Path::new("./x/y")));
    }

    #[cfg(unix)]
    #[test]
    fn unpack_rejects_symlink_chain_escape() {
        let mut tar_bytes = Vec::new();
        {
            let mut builder = tar::Builder::new(&mut tar_bytes);
            let mut h1 = tar::Header::new_gnu();
            h1.set_entry_type(tar::EntryType::Symlink);
            h1.set_size(0);
            h1.set_mode(0o777);
            builder
                .append_link(&mut h1, "a/b/c/s1", "../../..")
                .unwrap();

            let mut h2 = tar::Header::new_gnu();
            h2.set_entry_type(tar::EntryType::Symlink);
            h2.set_size(0);
            h2.set_mode(0o777);
            builder
                .append_link(&mut h2, "s2", "a/b/c/s1/../../../../etc/passwd")
                .unwrap();
            builder.finish().unwrap();
        }
        let compressed = ruzstd::encoding::compress_to_vec(
            tar_bytes.as_slice(),
            ruzstd::encoding::CompressionLevel::Fastest,
        );
        let mut file = tempfile::NamedTempFile::new().unwrap();
        file.write_all(&compressed).unwrap();
        file.flush().unwrap();

        let dest = tempfile::tempdir().unwrap();
        let err = unpack(file.path(), dest.path()).unwrap_err();
        assert!(matches!(err, StageFailure::BadBundle(_)), "{err:?}");
    }

    #[cfg(unix)]
    #[test]
    fn unpack_strips_suid_sgid_and_sticky_bits() {
        use std::os::unix::fs::PermissionsExt;
        let archive = write_zstd_tar(&[("nessa", 0o7755, b"#!/bin/sh\n")]);
        let dest = tempfile::tempdir().unwrap();
        unpack(archive.path(), dest.path()).unwrap();
        let mode = std::fs::symlink_metadata(dest.path().join("nessa"))
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o7777, 0o0755);
    }

    #[test]
    fn unpack_rejects_archive_exceeding_entry_limit() {
        let archive = write_zstd_tar(&[
            ("nessa", 0o755, b"bin"),
            ("a", 0o644, b"1"),
            ("b", 0o644, b"2"),
        ]);
        let dest = tempfile::tempdir().unwrap();
        let err = unpack_with_limits(archive.path(), dest.path(), 1024 * 1024, 2).unwrap_err();
        assert!(matches!(err, StageFailure::BadBundle(_)), "{err:?}");
    }

    #[test]
    fn unpack_rejects_archive_exceeding_decompressed_byte_limit() {
        let payload = vec![b'A'; 16 * 1024];
        let archive = write_zstd_tar(&[("nessa", 0o755, &payload)]);
        let dest = tempfile::tempdir().unwrap();
        let err = unpack_with_limits(archive.path(), dest.path(), 4096, 100).unwrap_err();
        assert!(matches!(err, StageFailure::BadBundle(_)), "{err:?}");
    }
}
