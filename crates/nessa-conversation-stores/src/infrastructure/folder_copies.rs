use crate::application::{CopyRefusal, FolderPack, SeedChunk, SeedState};
use crate::domain::COPY_CHUNK_BYTES;
use sha2::{Digest, Sha256};
use std::collections::HashSet;
use std::fs::{self, File};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Component, Path, PathBuf};

const MAX_COPY_BYTES: u64 = crate::domain::MAX_COPY_BYTES as u64;

const SEEDED: &str = "seeded";

const EXCLUDE: &str = ".git/info/exclude";

const SECRET: &str = "NESSA.secret";

#[derive(Default)]
struct Carried {
    files: Vec<PathBuf>,
    secrets: Vec<PathBuf>,
    exclude: Option<Vec<u8>>,
}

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

    fn pack_path(&self, key: &str, digest: &str) -> PathBuf {
        self.packs(key)
            .join(format!("{}.tar.gz", &digest["sha256:".len()..]))
    }

    fn seeds(&self, key: &str) -> PathBuf {
        self.root.join("seeds").join(key)
    }

    pub(super) fn pack(&self, key: &str, folder: &Path) -> Result<FolderPack, CopyRefusal> {
        let packs = self.packs(key);
        let parent = packs.as_path();
        fs::create_dir_all(parent).map_err(unavailable)?;
        let carried = self.carried(folder)?;
        let history = folder.join(".git").is_dir();
        let packed = match write_pack(parent, folder, &carried, history)? {
            Some(packed) => Some((packed, history)),
            None if history => write_pack(parent, folder, &carried, false)?.map(|p| (p, false)),
            None => None,
        };
        let Some(((staged, size, digest), history)) = packed else {
            return Err(CopyRefusal::TooLarge);
        };
        let target = self.pack_path(key, &digest);
        staged
            .persist(&target)
            .map_err(|error| unavailable(error.error))?;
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
        let mut options = fs::OpenOptions::new();
        options.create(true).append(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
        let mut file = options.open(&part).map_err(unavailable)?;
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
        if let Err(refusal) = self.unpack(whole, folder) {
            if refusal == CopyRefusal::TooLarge {
                let _ = fs::remove_file(&part);
            }
            return Err(refusal);
        }
        fs::write(seeds.join(SEEDED), chunk.digest.as_bytes()).map_err(unavailable)?;
        clear_parts(&seeds);
        Ok(SeedState::Seeded)
    }

    fn carried(&self, folder: &Path) -> Result<Carried, CopyRefusal> {
        if let Some(root) = work_tree_of(folder) {
            let files = self.git_files(folder).ok_or_else(|| {
                tracing::warn!("git could not list a project's files to copy");
                CopyRefusal::Unavailable
            })?;
            let mut secrets: Vec<PathBuf> = ignored_secrets(root)?
                .into_iter()
                .filter_map(|path| {
                    root.join(path)
                        .strip_prefix(folder)
                        .ok()
                        .map(Path::to_owned)
                })
                .collect();
            if secrets.is_empty() {
                return Ok(Carried {
                    files,
                    ..Carried::default()
                });
            }
            let exclude = excluding(folder, &secrets)?;
            secrets = self.ignored_in_a_copy(folder, &secrets, &files, &exclude)?;
            for path in &secrets {
                match File::open(folder.join(path)) {
                    Err(error) if error.kind() != io::ErrorKind::NotFound => {
                        tracing::warn!(path = %path.display(), "a project's secret file cannot be read");
                        return Err(unavailable(error));
                    }
                    _ => {}
                }
            }
            return Ok(Carried {
                files,
                secrets,
                exclude: Some(exclude),
            });
        }
        let mut files = Vec::new();
        walk(folder, Path::new(""), &mut files).map_err(unavailable)?;
        Ok(Carried {
            files,
            ..Carried::default()
        })
    }

    fn unpack(&self, mut file: File, folder: &Path) -> Result<(), CopyRefusal> {
        let mut declared: u64 = 0;
        let mut secrets = Vec::new();
        let (mut archive, exceeded) = archive(&file)?;
        for entry in archive.entries().map_err(|_| unpack_error(&exceeded))? {
            let mut entry = entry.map_err(|_| unpack_error(&exceeded))?;
            if entry.header().entry_type().is_file() {
                declared = declared.saturating_add(entry.size());
                if declared > MAX_UNPACKED_BYTES {
                    return Err(CopyRefusal::TooLarge);
                }
                if is_secret(&mut entry, &exceeded)? {
                    secrets.push(path_of(&entry)?);
                }
            }
        }
        if exceeded.load(std::sync::atomic::Ordering::Relaxed) {
            return Err(CopyRefusal::TooLarge);
        }
        secrets.retain(|path| plain(path));
        place(&mut file, folder, |secret, _| !secret)?;
        if secrets.is_empty() {
            return Ok(());
        }
        let ignored = self.ignored_there(folder, &secrets)?;
        if ignored.len() < secrets.len() {
            tracing::warn!(
                "a copy's own rules would let a secret be committed, so it stays behind"
            );
        }
        place(&mut file, folder, |secret, path| {
            secret && ignored.contains(path)
        })
    }

    fn ignored_there(
        &self,
        folder: &Path,
        secrets: &[PathBuf],
    ) -> Result<HashSet<PathBuf>, CopyRefusal> {
        let within = self
            .git(folder)
            .args(["rev-parse", "--is-inside-work-tree"])
            .output()
            .map_err(unavailable)?;
        let ignored = if within.status.success() {
            self.ignored_in(folder, secrets)?
        } else {
            let rules: HashSet<PathBuf> = secrets
                .iter()
                .flat_map(|path| path.ancestors().skip(1))
                .map(|at| at.join(".gitignore"))
                .collect();
            let exclude = fs::read(folder.join(EXCLUDE)).map_err(unavailable)?;
            self.ignored_in_a_copy(folder, secrets, &Vec::from_iter(rules), &exclude)?
        };
        Ok(ignored.into_iter().collect())
    }

    fn ignored_in_a_copy(
        &self,
        folder: &Path,
        secrets: &[PathBuf],
        carried: &[PathBuf],
        exclude: &[u8],
    ) -> Result<Vec<PathBuf>, CopyRefusal> {
        let copy = tempfile::tempdir().map_err(unavailable)?;
        let made = self
            .git(copy.path())
            .args(["init", "--quiet", "--template="])
            .status()
            .map_err(unavailable)?;
        if !made.success() {
            tracing::warn!("git could not make a folder to ask in");
            return Err(CopyRefusal::Unavailable);
        }
        fs::create_dir_all(copy.path().join(".git/info")).map_err(unavailable)?;
        fs::write(copy.path().join(EXCLUDE), exclude).map_err(unavailable)?;
        let rules = carried
            .iter()
            .filter(|path| path.file_name().is_some_and(|name| name == ".gitignore"))
            .filter(|path| file_beneath(folder, path));
        for path in rules {
            let there = copy.path().join(path);
            if let Some(parent) = there.parent() {
                fs::create_dir_all(parent).map_err(unavailable)?;
            }
            fs::copy(folder.join(path), there).map_err(unavailable)?;
        }
        self.ignored_in(copy.path(), secrets)
    }

    fn ignored_in(&self, folder: &Path, secrets: &[PathBuf]) -> Result<Vec<PathBuf>, CopyRefusal> {
        let mut asked = tempfile::tempfile().map_err(unavailable)?;
        for path in secrets {
            asked
                .write_all(b"./")
                .and_then(|()| asked.write_all(path.as_os_str().as_encoded_bytes()))
                .and_then(|()| asked.write_all(&[0]))
                .map_err(unavailable)?;
        }
        asked.seek(SeekFrom::Start(0)).map_err(unavailable)?;
        let answer = self
            .git(folder)
            .args(["-c", "core.excludesFile="])
            .args(["check-ignore", "-z", "--stdin"])
            .stdin(asked)
            .output()
            .map_err(unavailable)?;
        if !matches!(answer.status.code(), Some(0 | 1)) {
            tracing::warn!("git could not say which secrets a copy would ignore");
            return Err(CopyRefusal::Unavailable);
        }
        Ok(answer
            .stdout
            .split(|byte| *byte == 0)
            .filter_map(|path| std::str::from_utf8(path.strip_prefix(b"./")?).ok())
            .map(PathBuf::from)
            .collect())
    }

    #[allow(clippy::disallowed_types)]
    fn git(&self, folder: &Path) -> std::process::Command {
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
        command
            .env("GIT_OPTIONAL_LOCKS", "0")
            .env("GIT_TERMINAL_PROMPT", "0")
            .env("LC_ALL", "C")
            .current_dir(folder)
            .stdin(std::process::Stdio::null())
            .stderr(std::process::Stdio::null());
        command
    }

    fn git_files(&self, folder: &Path) -> Option<Vec<PathBuf>> {
        let output = self
            .git(folder)
            .args([
                "ls-files",
                "-z",
                "--cached",
                "--others",
                "--exclude-standard",
            ])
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

fn excluding(folder: &Path, secrets: &[PathBuf]) -> Result<Vec<u8>, CopyRefusal> {
    let mut rules = if file_beneath(folder, Path::new(EXCLUDE)) {
        fs::read(folder.join(EXCLUDE)).map_err(unavailable)?
    } else {
        Vec::new()
    };
    for path in secrets {
        rules.extend_from_slice(b"\n/");
        for byte in path.as_os_str().as_encoded_bytes() {
            if matches!(byte, b'\\' | b'*' | b'?' | b'[' | b' ') {
                rules.push(b'\\');
            }
            rules.push(*byte);
        }
    }
    rules.push(b'\n');
    Ok(rules)
}

#[cfg(unix)]
fn ignored_secrets(root: &Path) -> Result<Vec<String>, CopyRefusal> {
    workspace_sdk::moving::ignored_secrets(root).map_err(|error| {
        tracing::warn!(%error, "a project's ignored secrets could not be listed");
        CopyRefusal::Unavailable
    })
}

#[cfg(not(unix))]
fn ignored_secrets(_: &Path) -> Result<Vec<String>, CopyRefusal> {
    Ok(Vec::new())
}

fn work_tree_of(folder: &Path) -> Option<&Path> {
    folder
        .ancestors()
        .find(|at| fs::symlink_metadata(at.join(".git")).is_ok())
}

fn file_beneath(folder: &Path, relative: &Path) -> bool {
    if !plain(relative) {
        return false;
    }
    let mut at = folder.to_path_buf();
    let mut parts = relative.components().peekable();
    while let Some(part) = parts.next() {
        at.push(part);
        let Ok(meta) = fs::symlink_metadata(&at) else {
            return false;
        };
        let last = parts.peek().is_none();
        if (last && !meta.file_type().is_file()) || (!last && !meta.file_type().is_dir()) {
            return false;
        }
    }
    true
}

fn plain(path: &Path) -> bool {
    path.components()
        .all(|part| matches!(part, Component::Normal(_)))
}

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

fn write_pack(
    dir: &Path,
    folder: &Path,
    carried: &Carried,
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
    let mut all = carried.files.clone();
    if history {
        let mut kept = Vec::new();
        walk_all(folder, Path::new(".git"), &mut kept).map_err(unavailable)?;
        all.extend(kept);
    }
    let too_large = |_: &io::Error| over.load(std::sync::atomic::Ordering::Relaxed);
    if let Some(exclude) = &carried.exclude {
        all.retain(|path| path != Path::new(EXCLUDE));
        let mut header = tar::Header::new_gnu();
        header.set_size(exclude.len() as u64);
        header.set_mode(0o644);
        match builder.append_data(&mut header, EXCLUDE, exclude.as_slice()) {
            Ok(()) => {}
            Err(error) if too_large(&error) => return Ok(None),
            Err(error) => return Err(unavailable(error)),
        }
    }
    let marked = carried.secrets.iter().map(|path| (path, true));
    for (path, secret) in all.iter().map(|path| (path, false)).chain(marked) {
        if !file_beneath(folder, path) {
            continue;
        }
        let Ok(mut source) = File::open(folder.join(path)) else {
            continue;
        };
        let mark = secret.then_some((SECRET, b"1".as_slice()));
        let written = builder
            .append_pax_extensions(mark)
            .and_then(|()| builder.append_file(path, &mut source));
        match written {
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

#[cfg(not(test))]
const MAX_UNPACKED_BYTES: u64 = 16 * MAX_COPY_BYTES;
#[cfg(test)]
const MAX_UNPACKED_BYTES: u64 = 1 << 20;

// Allow tar header and trailer overhead above MAX_UNPACKED_BYTES while hard-capping
// decompression bombs (such as oversized PAX headers or trailing zero padding).
const MAX_DECOMPRESSED_STREAM_BYTES: u64 = MAX_UNPACKED_BYTES + (MAX_UNPACKED_BYTES / 4);
const MAX_EXCLUDE_BYTES: u64 = 1 << 20;

struct CappedUnpack<R> {
    inner: io::Take<R>,
    remaining: u64,
    exceeded: std::sync::Arc<std::sync::atomic::AtomicBool>,
}

impl<R: Read> Read for CappedUnpack<R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let read = self.inner.read(buf)?;
        if read as u64 > self.remaining {
            self.remaining = 0;
            self.exceeded
                .store(true, std::sync::atomic::Ordering::Relaxed);
            return Err(io::Error::other("unpacked stream too large"));
        }
        self.remaining -= read as u64;
        Ok(read)
    }
}

fn unpack_error(exceeded: &std::sync::atomic::AtomicBool) -> CopyRefusal {
    if exceeded.load(std::sync::atomic::Ordering::Relaxed) {
        CopyRefusal::TooLarge
    } else {
        CopyRefusal::Mismatch
    }
}

fn archive(
    file: &File,
) -> Result<
    (
        tar::Archive<impl Read>,
        std::sync::Arc<std::sync::atomic::AtomicBool>,
    ),
    CopyRefusal,
> {
    let file = file.try_clone().map_err(unavailable)?;
    let exceeded = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let decoder = flate2::read::GzDecoder::new(io::BufReader::new(file))
        .take(MAX_DECOMPRESSED_STREAM_BYTES.saturating_add(1));
    let capped = CappedUnpack {
        inner: decoder,
        remaining: MAX_DECOMPRESSED_STREAM_BYTES,
        exceeded: exceeded.clone(),
    };
    Ok((tar::Archive::new(capped), exceeded))
}

fn is_secret<R: Read>(
    entry: &mut tar::Entry<'_, R>,
    exceeded: &std::sync::atomic::AtomicBool,
) -> Result<bool, CopyRefusal> {
    let marks = entry
        .pax_extensions()
        .map_err(|_| unpack_error(exceeded))?;
    Ok(marks
        .into_iter()
        .flatten()
        .flatten()
        .any(|mark| mark.key_bytes() == SECRET.as_bytes()))
}

fn path_of<R: Read>(entry: &tar::Entry<'_, R>) -> Result<PathBuf, CopyRefusal> {
    entry
        .path()
        .map(|path| path.into_owned())
        .map_err(|_| CopyRefusal::Mismatch)
}

fn place(
    file: &mut File,
    folder: &Path,
    wanted: impl Fn(bool, &Path) -> bool,
) -> Result<(), CopyRefusal> {
    file.seek(SeekFrom::Start(0)).map_err(unavailable)?;
    let (mut archive, exceeded) = archive(file)?;
    for entry in archive.entries().map_err(|_| unpack_error(&exceeded))? {
        let mut entry = entry.map_err(|_| unpack_error(&exceeded))?;
        let kind = entry.header().entry_type();
        if !(kind.is_file() || kind.is_dir()) {
            continue;
        }
        let path = path_of(&entry)?;
        if !plain(&path) || !wanted(is_secret(&mut entry, &exceeded)?, &path) {
            continue;
        }
        let (dirs, name) = if kind.is_dir() {
            (path.as_path(), None)
        } else {
            (
                path.parent().unwrap_or(Path::new("")),
                path.file_name().map(std::ffi::OsString::from),
            )
        };
        let excludes = path == Path::new(EXCLUDE);
        let Some(parent) = dir_beneath(folder, dirs)? else {
            if excludes {
                tracing::warn!("a copy's list of excluded files cannot be written");
                return Err(CopyRefusal::Unavailable);
            }
            continue;
        };
        let Some(name) = name else {
            continue;
        };
        if parent.entry_exists(&name)? {
            if excludes {
                also_exclude(&parent, &name, &mut entry, &exceeded)?;
            }
            continue;
        }
        let mode = entry.header().mode().ok();
        parent.write_noclobber(&name, mode, &mut entry, &exceeded)?;
    }
    if exceeded.load(std::sync::atomic::Ordering::Relaxed) {
        return Err(CopyRefusal::TooLarge);
    }
    Ok(())
}

fn also_exclude(
    parent: &AnchoredDir,
    name: &std::ffi::OsStr,
    arriving: &mut impl Read,
    exceeded: &std::sync::atomic::AtomicBool,
) -> Result<(), CopyRefusal> {
    let mut rules = parent.read_regular_capped(name, MAX_EXCLUDE_BYTES)?;
    let mut more = Vec::new();
    arriving
        .take(MAX_EXCLUDE_BYTES + 1)
        .read_to_end(&mut more)
        .map_err(|_| unpack_error(exceeded))?;
    if more.len() as u64 > MAX_EXCLUDE_BYTES {
        return Err(CopyRefusal::TooLarge);
    }
    if rules.ends_with(&more) {
        return Ok(());
    }
    if (rules.len() + more.len() + 1) as u64 > MAX_EXCLUDE_BYTES {
        return Err(CopyRefusal::TooLarge);
    }
    rules.push(b'\n');
    rules.extend(more);
    parent.replace_regular(name, &rules)
}

#[cfg(unix)]
struct AnchoredDir(std::os::fd::OwnedFd);

#[cfg(unix)]
struct UnlinkGuard<'a> {
    dir: &'a AnchoredDir,
    name: std::ffi::CString,
    armed: bool,
}

#[cfg(unix)]
impl Drop for UnlinkGuard<'_> {
    fn drop(&mut self) {
        if self.armed {
            use std::os::fd::AsRawFd;
            unsafe {
                libc::unlinkat(self.dir.0.as_raw_fd(), self.name.as_ptr(), 0);
            }
        }
    }
}

#[cfg(unix)]
fn c_name(name: &std::ffi::OsStr) -> Result<std::ffi::CString, CopyRefusal> {
    use std::os::unix::ffi::OsStrExt;
    std::ffi::CString::new(name.as_bytes()).map_err(|_| CopyRefusal::Invalid)
}

#[cfg(unix)]
impl AnchoredDir {
    fn open_root(folder: &Path) -> Result<Self, CopyRefusal> {
        use std::os::fd::FromRawFd;
        use std::os::unix::ffi::OsStrExt;
        let path = std::ffi::CString::new(folder.as_os_str().as_bytes())
            .map_err(|_| CopyRefusal::Invalid)?;
        let fd = unsafe {
            libc::open(
                path.as_ptr(),
                libc::O_RDONLY | libc::O_DIRECTORY | libc::O_CLOEXEC,
            )
        };
        if fd < 0 {
            return Err(unavailable(io::Error::last_os_error()));
        }
        Ok(Self(unsafe { std::os::fd::OwnedFd::from_raw_fd(fd) }))
    }

    fn step_or_create(&self, part: &std::ffi::OsStr) -> Result<Option<Self>, CopyRefusal> {
        use std::os::fd::{AsRawFd, FromRawFd};
        let name = c_name(part)?;
        let rc = unsafe { libc::mkdirat(self.0.as_raw_fd(), name.as_ptr(), 0o755) };
        if rc != 0 {
            let error = io::Error::last_os_error();
            if error.kind() != io::ErrorKind::AlreadyExists {
                return Err(unavailable(error));
            }
        }
        let fd = unsafe {
            libc::openat(
                self.0.as_raw_fd(),
                name.as_ptr(),
                libc::O_RDONLY | libc::O_DIRECTORY | libc::O_NOFOLLOW | libc::O_CLOEXEC,
            )
        };
        if fd < 0 {
            let error = io::Error::last_os_error();
            if matches!(error.raw_os_error(), Some(libc::ELOOP | libc::ENOTDIR)) {
                return Ok(None);
            }
            return Err(unavailable(error));
        }
        Ok(Some(Self(unsafe { std::os::fd::OwnedFd::from_raw_fd(fd) })))
    }

    fn entry_exists(&self, part: &std::ffi::OsStr) -> Result<bool, CopyRefusal> {
        use std::os::fd::AsRawFd;
        let name = c_name(part)?;
        let mut stat: libc::stat = unsafe { std::mem::zeroed() };
        let rc = unsafe {
            libc::fstatat(
                self.0.as_raw_fd(),
                name.as_ptr(),
                &mut stat,
                libc::AT_SYMLINK_NOFOLLOW,
            )
        };
        if rc == 0 {
            Ok(true)
        } else {
            let error = io::Error::last_os_error();
            if error.kind() == io::ErrorKind::NotFound {
                Ok(false)
            } else {
                Err(unavailable(error))
            }
        }
    }

    fn create_temp(&self, mode: u32) -> Result<(File, UnlinkGuard<'_>), CopyRefusal> {
        use std::os::fd::{AsRawFd, FromRawFd};
        for _ in 0..16 {
            let raw_name = format!(".nessa-copy-{}", uuid::Uuid::new_v4());
            let name = std::ffi::CString::new(raw_name).map_err(|_| CopyRefusal::Invalid)?;
            let fd = unsafe {
                libc::openat(
                    self.0.as_raw_fd(),
                    name.as_ptr(),
                    libc::O_WRONLY | libc::O_CREAT | libc::O_EXCL | libc::O_NOFOLLOW | libc::O_CLOEXEC,
                    mode as libc::c_uint,
                )
            };
            if fd >= 0 {
                let file = unsafe { File::from_raw_fd(fd) };
                let guard = UnlinkGuard {
                    dir: self,
                    name,
                    armed: true,
                };
                return Ok((file, guard));
            }
            let error = io::Error::last_os_error();
            if error.kind() != io::ErrorKind::AlreadyExists {
                return Err(unavailable(error));
            }
        }
        Err(unavailable(io::Error::new(
            io::ErrorKind::AlreadyExists,
            "could not create unique temporary file",
        )))
    }

    fn write_noclobber(
        &self,
        part: &std::ffi::OsStr,
        mode: Option<u32>,
        src: &mut impl Read,
        exceeded: &std::sync::atomic::AtomicBool,
    ) -> Result<(), CopyRefusal> {
        use std::os::fd::AsRawFd;
        let target = c_name(part)?;
        let (mut staged, guard) = self.create_temp(0o600)?;
        io::copy(src, &mut staged).map_err(|_| unpack_error(exceeded))?;
        if let Some(mode) = mode {
            let rc = unsafe { libc::fchmod(staged.as_raw_fd(), (mode & 0o777) as libc::mode_t) };
            if rc != 0 {
                return Err(unavailable(io::Error::last_os_error()));
            }
        }
        drop(staged);
        let rc = unsafe {
            libc::linkat(
                self.0.as_raw_fd(),
                guard.name.as_ptr(),
                self.0.as_raw_fd(),
                target.as_ptr(),
                0,
            )
        };
        if rc != 0 {
            let error = io::Error::last_os_error();
            if error.kind() != io::ErrorKind::AlreadyExists {
                return Err(unavailable(error));
            }
        }
        // Dropping `guard` unlinks the temporary name while leaving `target` intact.
        drop(guard);
        Ok(())
    }

    fn read_regular_capped(
        &self,
        part: &std::ffi::OsStr,
        cap: u64,
    ) -> Result<Vec<u8>, CopyRefusal> {
        use std::os::fd::{AsRawFd, FromRawFd};
        let name = c_name(part)?;
        let fd = unsafe {
            libc::openat(
                self.0.as_raw_fd(),
                name.as_ptr(),
                libc::O_RDONLY | libc::O_NOFOLLOW | libc::O_CLOEXEC | libc::O_NONBLOCK,
            )
        };
        if fd < 0 {
            let error = io::Error::last_os_error();
            if error.raw_os_error() == Some(libc::ELOOP) {
                tracing::warn!("a copy's list of excluded files is no plain file");
                return Err(CopyRefusal::Unavailable);
            }
            return Err(unavailable(error));
        }
        let file = unsafe { File::from_raw_fd(fd) };
        let meta = file.metadata().map_err(unavailable)?;
        if !meta.file_type().is_file() {
            tracing::warn!("a copy's list of excluded files is no plain file");
            return Err(CopyRefusal::Unavailable);
        }
        let mut bytes = Vec::new();
        file.take(cap + 1)
            .read_to_end(&mut bytes)
            .map_err(unavailable)?;
        if bytes.len() as u64 > cap {
            return Err(CopyRefusal::TooLarge);
        }
        Ok(bytes)
    }

    fn replace_regular(&self, part: &std::ffi::OsStr, bytes: &[u8]) -> Result<(), CopyRefusal> {
        use std::os::fd::AsRawFd;
        let target = c_name(part)?;
        let (mut staged, mut guard) = self.create_temp(0o644)?;
        staged.write_all(bytes).map_err(unavailable)?;
        drop(staged);
        let rc = unsafe {
            libc::renameat(
                self.0.as_raw_fd(),
                guard.name.as_ptr(),
                self.0.as_raw_fd(),
                target.as_ptr(),
            )
        };
        if rc != 0 {
            return Err(unavailable(io::Error::last_os_error()));
        }
        guard.armed = false;
        Ok(())
    }
}

#[cfg(not(unix))]
struct AnchoredDir(PathBuf);

#[cfg(not(unix))]
impl AnchoredDir {
    fn open_root(folder: &Path) -> Result<Self, CopyRefusal> {
        Ok(Self(folder.to_path_buf()))
    }

    fn step_or_create(&self, part: &std::ffi::OsStr) -> Result<Option<Self>, CopyRefusal> {
        let next = self.0.join(part);
        match fs::create_dir(&next) {
            Ok(()) => {}
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
            Err(error) => return Err(unavailable(error)),
        }
        let meta = fs::symlink_metadata(&next).map_err(unavailable)?;
        if !meta.file_type().is_dir() {
            return Ok(None);
        }
        Ok(Some(Self(next)))
    }

    fn entry_exists(&self, part: &std::ffi::OsStr) -> Result<bool, CopyRefusal> {
        Ok(fs::symlink_metadata(self.0.join(part)).is_ok())
    }

    fn write_noclobber(
        &self,
        part: &std::ffi::OsStr,
        _mode: Option<u32>,
        src: &mut impl Read,
        exceeded: &std::sync::atomic::AtomicBool,
    ) -> Result<(), CopyRefusal> {
        let target = self.0.join(part);
        let mut staged = tempfile::Builder::new()
            .prefix(".nessa-copy-")
            .tempfile_in(&self.0)
            .map_err(unavailable)?;
        io::copy(src, &mut staged).map_err(|_| unpack_error(exceeded))?;
        match staged.persist_noclobber(&target) {
            Ok(_) => Ok(()),
            Err(error) if error.error.kind() == io::ErrorKind::AlreadyExists => Ok(()),
            Err(error) => Err(unavailable(error.error)),
        }
    }

    fn read_regular_capped(
        &self,
        part: &std::ffi::OsStr,
        cap: u64,
    ) -> Result<Vec<u8>, CopyRefusal> {
        let target = self.0.join(part);
        let meta = fs::symlink_metadata(&target).map_err(unavailable)?;
        if !meta.file_type().is_file() {
            tracing::warn!("a copy's list of excluded files is no plain file");
            return Err(CopyRefusal::Unavailable);
        }
        let file = File::open(&target).map_err(unavailable)?;
        let mut bytes = Vec::new();
        file.take(cap + 1)
            .read_to_end(&mut bytes)
            .map_err(unavailable)?;
        if bytes.len() as u64 > cap {
            return Err(CopyRefusal::TooLarge);
        }
        Ok(bytes)
    }

    fn replace_regular(&self, part: &std::ffi::OsStr, bytes: &[u8]) -> Result<(), CopyRefusal> {
        let target = self.0.join(part);
        let mut staged = tempfile::NamedTempFile::new_in(&self.0).map_err(unavailable)?;
        staged.write_all(bytes).map_err(unavailable)?;
        staged
            .persist(&target)
            .map(|_| ())
            .map_err(|error| unavailable(error.error))
    }
}

fn dir_beneath(folder: &Path, relative: &Path) -> Result<Option<AnchoredDir>, CopyRefusal> {
    let mut current = AnchoredDir::open_root(folder)?;
    for part in relative.components() {
        let Component::Normal(name) = part else {
            return Ok(None);
        };
        let Some(next) = current.step_or_create(name)? else {
            return Ok(None);
        };
        current = next;
    }
    Ok(Some(current))
}

fn clear_parts(seeds: &Path) {
    if let Ok(entries) = fs::read_dir(seeds) {
        for entry in entries.flatten() {
            if entry.path().extension().is_some_and(|ext| ext == "part") {
                let _ = fs::remove_file(entry.path());
            }
        }
    }
}

#[cfg(feature = "own-tests")]
#[cfg(test)]
#[path = "../../tests/conversation/folder_copies.rs"]
mod tests;
