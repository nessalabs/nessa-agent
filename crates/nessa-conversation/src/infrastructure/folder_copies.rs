//! A project's folder, copied once into its twin on a box
//! (docs/state/services/desktop/workspace/project-place.md). The Mac's
//! gateway packs the folder into one gzipped tar, kept until the next pack of
//! the same channel; the window reads it in pieces and hands them to the
//! box's gateway, which stages them and, once every byte is there and their
//! digest is the one named, unpacks them into the twin's folder. That folder
//! is then marked as holding a copy, and every later piece is answered
//! `seeded`: the copy lands once.
//!
//! What a copy holds: in a Git work tree, the files Git would carry (tracked,
//! and untracked ones not ignored) and the `.git` folder, unless that makes
//! the pack too large, when it is left out; elsewhere every file. Only
//! regular files and folders: a symbolic link is left behind, so nothing in
//! a copy can point outside the twin's folder.
//!
//! This module is a process adapter: it runs `git ls-files` to know which
//! files Git would carry.

use crate::application::{CopyRefusal, FolderPack, SeedChunk, SeedState};
use crate::domain::COPY_CHUNK_BYTES;
use sha2::{Digest, Sha256};
use std::fs::{self, File};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Component, Path, PathBuf};

/// The most bytes a packed copy may take (x-channelRules maxCopyBytes).
const MAX_COPY_BYTES: u64 = crate::domain::MAX_COPY_BYTES as u64;

const SEEDED: &str = "seeded";

/// Where packs and staged copies are kept: under the gateway's data folder,
/// which no agent works in.
pub(super) struct Copies {
    root: PathBuf,
    git: PathBuf,
}

impl Copies {
    pub(super) fn new(data: &Path) -> Self {
        Self {
            root: data.join("folder-copies"),
            git: PathBuf::from("git"),
        }
    }

    fn packs(&self, key: &str) -> PathBuf {
        self.root.join("packs").join(key)
    }

    /// A pack is named by its digest and never changes once written, so a
    /// read checks which pack it names by its name alone.
    fn pack_path(&self, key: &str, digest: &str) -> PathBuf {
        self.packs(key)
            .join(format!("{}.tar.gz", &digest["sha256:".len()..]))
    }

    fn seeds(&self, key: &str) -> PathBuf {
        self.root.join("seeds").join(key)
    }

    /// Packs `folder` as the copy of channel `key`, replacing its last pack.
    pub(super) fn pack(&self, key: &str, folder: &Path) -> Result<FolderPack, CopyRefusal> {
        let packs = self.packs(key);
        let parent = packs.as_path();
        fs::create_dir_all(parent).map_err(unavailable)?;
        let files = self.files(folder)?;
        let history = folder.join(".git").is_dir();
        let packed = match write_pack(parent, folder, &files, history)? {
            Some(packed) => Some((packed, history)),
            None if history => write_pack(parent, folder, &files, false)?.map(|p| (p, false)),
            None => None,
        };
        let Some(((staged, size, digest), history)) = packed else {
            return Err(CopyRefusal::TooLarge);
        };
        let target = self.pack_path(key, &digest);
        staged
            .persist(&target)
            .map_err(|error| unavailable(error.error))?;
        // Only the last pack is kept: a read naming an older one is gone.
        if let Ok(entries) = fs::read_dir(parent) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path != target && path.to_string_lossy().ends_with(".tar.gz") {
                    let _ = fs::remove_file(entry.path());
                }
            }
        }
        Ok(FolderPack {
            size,
            digest,
            history,
        })
    }

    /// Up to one piece of channel `key`'s pack from `offset`, when its last
    /// pack is the one `digest` names.
    pub(super) fn read(
        &self,
        key: &str,
        digest: &str,
        offset: u64,
    ) -> Result<Vec<u8>, CopyRefusal> {
        if !valid_digest(digest) {
            return Err(CopyRefusal::Invalid);
        }
        let mut file =
            File::open(self.pack_path(key, digest)).map_err(|error| match error.kind() {
                io::ErrorKind::NotFound => CopyRefusal::Gone,
                _ => unavailable(error),
            })?;
        let size = file.metadata().map_err(unavailable)?.len();
        if offset > size {
            return Err(CopyRefusal::Invalid);
        }
        file.seek(SeekFrom::Start(offset)).map_err(unavailable)?;
        let mut piece = Vec::with_capacity(COPY_CHUNK_BYTES);
        file.take(COPY_CHUNK_BYTES as u64)
            .read_to_end(&mut piece)
            .map_err(unavailable)?;
        Ok(piece)
    }

    /// Takes one piece of the copy into channel `key`'s folder. A piece not
    /// at the end of what is staged is not taken: the answer says where the
    /// staged bytes end, and the caller goes on from there.
    pub(super) fn receive(
        &self,
        key: &str,
        folder: &Path,
        chunk: &SeedChunk,
    ) -> Result<SeedState, CopyRefusal> {
        if chunk.size == 0
            || chunk.size > MAX_COPY_BYTES
            || chunk.data.len() > COPY_CHUNK_BYTES
            || !valid_digest(&chunk.digest)
        {
            return Err(CopyRefusal::Invalid);
        }
        let seeds = self.seeds(key);
        if seeds.join(SEEDED).is_file() {
            return Ok(SeedState::Seeded);
        }
        let part = seeds.join(format!("{}.part", &chunk.digest["sha256:".len()..]));
        if chunk.data.is_empty() && chunk.offset < chunk.size {
            let staged = fs::metadata(&part).map_or(0, |meta| meta.len());
            return Ok(SeedState::Receiving { received: staged });
        }
        fs::create_dir_all(&seeds).map_err(unavailable)?;
        if !part.is_file() {
            clear_parts(&seeds);
        }
        let mut file = fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&part)
            .map_err(unavailable)?;
        let staged = file.metadata().map_err(unavailable)?.len();
        if chunk.offset != staged || staged + chunk.data.len() as u64 > chunk.size {
            return Ok(SeedState::Receiving { received: staged });
        }
        file.write_all(&chunk.data).map_err(unavailable)?;
        file.sync_data().map_err(unavailable)?;
        let received = staged + chunk.data.len() as u64;
        if received < chunk.size {
            return Ok(SeedState::Receiving { received });
        }
        drop(file);
        let mut whole = File::open(&part).map_err(unavailable)?;
        if digest_of(&mut whole)? != chunk.digest {
            let _ = fs::remove_file(&part);
            return Err(CopyRefusal::Mismatch);
        }
        whole.seek(SeekFrom::Start(0)).map_err(unavailable)?;
        if let Err(refusal) = unpack(whole, folder) {
            if refusal == CopyRefusal::TooLarge {
                let _ = fs::remove_file(&part);
            }
            return Err(refusal);
        }
        fs::write(seeds.join(SEEDED), chunk.digest.as_bytes()).map_err(unavailable)?;
        clear_parts(&seeds);
        Ok(SeedState::Seeded)
    }

    /// The files of `folder` a copy holds, relative to it, `.git` aside.
    fn files(&self, folder: &Path) -> Result<Vec<PathBuf>, CopyRefusal> {
        if let Some(listed) = self.git_files(folder) {
            return Ok(listed);
        }
        let mut files = Vec::new();
        walk(folder, Path::new(""), &mut files).map_err(unavailable)?;
        Ok(files)
    }

    /// What Git would carry of `folder`, when it is in a work tree: tracked
    /// files and untracked ones it does not ignore. None when Git cannot say.
    #[allow(clippy::disallowed_types)]
    fn git_files(&self, folder: &Path) -> Option<Vec<PathBuf>> {
        let mut command = std::process::Command::new(&self.git);
        for name in [
            "GIT_DIR",
            "GIT_WORK_TREE",
            "GIT_INDEX_FILE",
            "GIT_OBJECT_DIRECTORY",
            "GIT_CONFIG_PARAMETERS",
        ] {
            command.env_remove(name);
        }
        let output = command
            .env("GIT_OPTIONAL_LOCKS", "0")
            .env("GIT_TERMINAL_PROMPT", "0")
            .env("LC_ALL", "C")
            .current_dir(folder)
            .args([
                "ls-files",
                "-z",
                "--cached",
                "--others",
                "--exclude-standard",
            ])
            .stdin(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .output()
            .ok()?;
        if !output.status.success() {
            return None;
        }
        Some(
            output
                .stdout
                .split(|byte| *byte == 0)
                .filter(|path| !path.is_empty())
                .filter_map(|path| std::str::from_utf8(path).ok())
                .map(PathBuf::from)
                .filter(|path| plain(path))
                .collect(),
        )
    }
}

fn unavailable(error: io::Error) -> CopyRefusal {
    tracing::warn!(%error, "a project's folder copy failed");
    CopyRefusal::Unavailable
}

fn valid_digest(digest: &str) -> bool {
    digest.len() == "sha256:".len() + 64
        && digest.starts_with("sha256:")
        && digest["sha256:".len()..]
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

fn digest_of(file: &mut File) -> Result<String, CopyRefusal> {
    file.seek(SeekFrom::Start(0)).map_err(unavailable)?;
    let mut hasher = Sha256::new();
    io::copy(file, &mut hasher).map_err(unavailable)?;
    Ok(format!("sha256:{:x}", hasher.finalize()))
}

/// A relative path with nothing but names in it.
fn plain(path: &Path) -> bool {
    path.components()
        .all(|part| matches!(part, Component::Normal(_)))
}

/// Every regular file under `folder/at`, relative to `folder`. Links are
/// not followed and not kept.
fn walk(folder: &Path, at: &Path, files: &mut Vec<PathBuf>) -> io::Result<()> {
    for entry in fs::read_dir(folder.join(at))? {
        let entry = entry?;
        let kind = entry.file_type()?;
        let path = at.join(entry.file_name());
        if kind.is_dir() {
            if path != Path::new(".git") {
                walk(folder, &path, files)?;
            }
        } else if kind.is_file() {
            files.push(path);
        }
    }
    Ok(())
}

/// Counts what passes through, and refuses past the most a copy may take,
/// saying so in `over` whatever the layers above make of the error.
struct Bounded<W> {
    inner: W,
    hasher: Sha256,
    written: u64,
    over: std::sync::Arc<std::sync::atomic::AtomicBool>,
}

impl<W: Write> Write for Bounded<W> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        if self.written + buf.len() as u64 > MAX_COPY_BYTES {
            self.over.store(true, std::sync::atomic::Ordering::Relaxed);
            return Err(io::Error::other("copy too large"));
        }
        let written = self.inner.write(buf)?;
        self.hasher.update(&buf[..written]);
        self.written += written as u64;
        Ok(written)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.inner.flush()
    }
}

/// The pack of `files` (and `.git` with `history`), staged beside where it
/// is kept: none when it would be too large.
fn write_pack(
    dir: &Path,
    folder: &Path,
    files: &[PathBuf],
    history: bool,
) -> Result<Option<(tempfile::NamedTempFile, u64, String)>, CopyRefusal> {
    let staged = tempfile::NamedTempFile::new_in(dir).map_err(unavailable)?;
    let file = staged.reopen().map_err(unavailable)?;
    let over = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let bounded = Bounded {
        inner: io::BufWriter::new(file),
        hasher: Sha256::new(),
        written: 0,
        over: over.clone(),
    };
    let mut builder = tar::Builder::new(flate2::write::GzEncoder::new(
        bounded,
        flate2::Compression::default(),
    ));
    builder.follow_symlinks(false);
    builder.mode(tar::HeaderMode::Complete);
    let mut all = files.to_vec();
    if history {
        let mut kept = Vec::new();
        walk_all(folder, Path::new(".git"), &mut kept).map_err(unavailable)?;
        all.extend(kept);
    }
    let too_large = |_: &io::Error| over.load(std::sync::atomic::Ordering::Relaxed);
    for path in &all {
        let source = folder.join(path);
        // A file Git lists may be gone from the disk (deleted, not staged).
        match fs::symlink_metadata(&source) {
            Ok(metadata) if metadata.is_file() => {}
            _ => continue,
        }
        match builder.append_path_with_name(&source, path) {
            Ok(()) => {}
            Err(error) if too_large(&error) => return Ok(None),
            Err(error) => return Err(unavailable(error)),
        }
    }
    let finished = builder
        .into_inner()
        .and_then(flate2::write::GzEncoder::finish);
    let mut bounded = match finished {
        Ok(bounded) => bounded,
        Err(error) if too_large(&error) => return Ok(None),
        Err(error) => return Err(unavailable(error)),
    };
    bounded.flush().map_err(unavailable)?;
    let digest = format!("sha256:{:x}", bounded.hasher.finalize_reset());
    let size = bounded.written;
    Ok(Some((staged, size, digest)))
}

/// Every regular file under `folder/at`, `.git` included.
fn walk_all(folder: &Path, at: &Path, files: &mut Vec<PathBuf>) -> io::Result<()> {
    for entry in fs::read_dir(folder.join(at))? {
        let entry = entry?;
        let kind = entry.file_type()?;
        let path = at.join(entry.file_name());
        if kind.is_dir() {
            walk_all(folder, &path, files)?;
        } else if kind.is_file() {
            files.push(path);
        }
    }
    Ok(())
}

/// Every regular file and folder of the pack into `folder`, never over a
/// file the folder holds already, and never outside it.
/// The most bytes a copy may unpack to: a small pack of very compressible
/// files must not fill the box's disk.
#[cfg(not(test))]
const MAX_UNPACKED_BYTES: u64 = 16 * MAX_COPY_BYTES;
#[cfg(test)]
const MAX_UNPACKED_BYTES: u64 = 1 << 20;

fn archive(file: &File) -> Result<tar::Archive<impl Read>, CopyRefusal> {
    let file = file.try_clone().map_err(unavailable)?;
    Ok(tar::Archive::new(flate2::read::GzDecoder::new(
        io::BufReader::new(file),
    )))
}

/// Unpacks `file` into `folder`, never over what is there and never through
/// a link already in it. The sizes the pack declares are added up before
/// anything is written: past `MAX_UNPACKED_BYTES` nothing is.
fn unpack(mut file: File, folder: &Path) -> Result<(), CopyRefusal> {
    let mut declared: u64 = 0;
    for entry in archive(&file)?
        .entries()
        .map_err(|_| CopyRefusal::Mismatch)?
    {
        let entry = entry.map_err(|_| CopyRefusal::Mismatch)?;
        if entry.header().entry_type().is_file() {
            declared = declared.saturating_add(entry.size());
            if declared > MAX_UNPACKED_BYTES {
                return Err(CopyRefusal::TooLarge);
            }
        }
    }
    file.seek(SeekFrom::Start(0)).map_err(unavailable)?;
    for entry in archive(&file)?
        .entries()
        .map_err(|_| CopyRefusal::Mismatch)?
    {
        let mut entry = entry.map_err(|_| CopyRefusal::Mismatch)?;
        let kind = entry.header().entry_type();
        if !(kind.is_file() || kind.is_dir()) {
            continue;
        }
        let path = entry
            .path()
            .map_err(|_| CopyRefusal::Mismatch)?
            .into_owned();
        if !plain(&path) {
            continue;
        }
        let (dirs, name) = if kind.is_dir() {
            (path.as_path(), None)
        } else {
            (
                path.parent().unwrap_or(Path::new("")),
                path.file_name().map(PathBuf::from),
            )
        };
        let Some(parent) = dir_beneath(folder, dirs)? else {
            continue;
        };
        let Some(name) = name else {
            continue;
        };
        let target = parent.join(name);
        if fs::symlink_metadata(&target).is_ok() {
            continue;
        }
        // Written whole beside it, then put in place only if nothing is
        // there: a copy cut off part way leaves no half file under the
        // file's own name for a later copy to take as the twin's own.
        let mut staged = tempfile::Builder::new()
            .prefix(".nessa-copy-")
            .tempfile_in(&parent)
            .map_err(unavailable)?;
        io::copy(&mut entry, &mut staged).map_err(|_| CopyRefusal::Mismatch)?;
        #[cfg(unix)]
        if let Ok(mode) = entry.header().mode() {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(staged.path(), fs::Permissions::from_mode(mode & 0o777))
                .map_err(unavailable)?;
        }
        match staged.persist_noclobber(&target) {
            Ok(_) => {}
            Err(error) if error.error.kind() == io::ErrorKind::AlreadyExists => {}
            Err(error) => return Err(unavailable(error.error)),
        }
    }
    Ok(())
}

/// `folder/relative`, made one folder at a time, when every step of it is a
/// folder of its own: `None` when one is a link or a file, so nothing is
/// written through a link the twin's folder already holds.
fn dir_beneath(folder: &Path, relative: &Path) -> Result<Option<PathBuf>, CopyRefusal> {
    let mut at = folder.to_path_buf();
    for part in relative.components() {
        at.push(part);
        match fs::create_dir(&at) {
            Ok(()) => {}
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
            Err(error) => return Err(unavailable(error)),
        }
        let meta = fs::symlink_metadata(&at).map_err(unavailable)?;
        if !meta.file_type().is_dir() {
            return Ok(None);
        }
    }
    Ok(Some(at))
}

/// Lets go of every staged copy: one copy is staged at a time.
fn clear_parts(seeds: &Path) {
    if let Ok(entries) = fs::read_dir(seeds) {
        for entry in entries.flatten() {
            if entry.path().extension().is_some_and(|ext| ext == "part") {
                let _ = fs::remove_file(entry.path());
            }
        }
    }
}

#[cfg(test)]
#[path = "../../tests/conversation/folder_copies.rs"]
mod tests;
