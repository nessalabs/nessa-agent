#![allow(clippy::disallowed_types)]

use nessa_changes::application::{
    BaseFacts, BlobRead, ChangesFuture, Opened, RepositoryReader, RepositoryRoot, SourceError,
    Tracked, TrackedRow, Untracked, UntrackedPath, WorktreeKind, WorktreeRead,
};
use nessa_changes::domain::{
    BlobHasher, ChangedStatus, ObjectFormat, ObjectId, RepoPath, GITLINK_MODE,
};
use std::collections::HashMap;
use std::ffi::OsStr;
use std::io::{ErrorKind, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

const SHA1_EMPTY_TREE: &str = "4b825dc642cb6eb9a060e54bf8d69288fbee4904";
const SHA256_EMPTY_TREE: &str = "6ef19b41225c5369f1c104d45d8d85efa9b057b53b14b4b9b939dd74decc5321";
const BASE_REFS: [&str; 5] = [
    "refs/remotes/origin/HEAD",
    "refs/remotes/origin/main",
    "refs/remotes/origin/master",
    "refs/heads/main",
    "refs/heads/master",
];
const MIN_GIT: (u32, u32) = (2, 44);
const SCRUBBED_ENV: [&str; 8] = [
    "GIT_DIR",
    "GIT_WORK_TREE",
    "GIT_INDEX_FILE",
    "GIT_OBJECT_DIRECTORY",
    "GIT_ALTERNATE_OBJECT_DIRECTORIES",
    "GIT_EXTERNAL_DIFF",
    "GIT_CONFIG_PARAMETERS",
    "GIT_NAMESPACE",
];

/// Read-only git, run as a process, and plain file reads. Every call runs
/// with optional locks off, no lazy fetch, attributes from the empty tree
/// and no attributes file but the repository's own, every filter driver
/// configured anywhere emptied, no fsmonitor, no external diff and no
/// textconv, so it writes nothing into the repository and runs no program
/// any configuration names.
#[derive(Clone)]
pub struct GitRepositoryReader(Arc<Git>);

struct Git {
    program: PathBuf,
    version: OnceLock<Result<(), SourceError>>,
    /// The filter drivers configured for each root when it was last opened.
    filters: Mutex<HashMap<PathBuf, Vec<String>>>,
}

impl GitRepositoryReader {
    /// `program` is the git to run, `git` from `PATH` in production.
    pub fn new(program: impl Into<PathBuf>) -> Self {
        Self(Arc::new(Git {
            program: program.into(),
            version: OnceLock::new(),
            filters: Mutex::new(HashMap::new()),
        }))
    }
}

impl Git {
    fn command(&self, directory: &Path, format: Option<ObjectFormat>) -> Command {
        let mut command = Command::new(&self.program);
        for name in SCRUBBED_ENV {
            command.env_remove(name);
        }
        command
            .env("GIT_OPTIONAL_LOCKS", "0")
            .env("GIT_TERMINAL_PROMPT", "0")
            .env("GIT_NO_LAZY_FETCH", "1")
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_ATTR_NOSYSTEM", "1")
            .env("LC_ALL", "C")
            .current_dir(directory)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        command.arg("--no-lazy-fetch");
        if let Some(format) = format {
            command.arg(format!("--attr-source={}", empty_tree(format)));
            let filters = self.filters.lock().unwrap_or_else(PoisonError::into_inner);
            for driver in filters.get(directory).into_iter().flatten() {
                for key in ["clean", "smudge", "process"] {
                    command.arg("-c").arg(format!("filter.{driver}.{key}="));
                }
                command
                    .arg("-c")
                    .arg(format!("filter.{driver}.required=false"));
            }
        }
        command.args([
            "-c",
            "core.attributesFile=",
            "-c",
            "core.fsmonitor=false",
            "-c",
            "diff.external=",
            "-c",
            "core.quotepath=false",
            "-c",
            "core.autocrlf=false",
        ]);
        command
    }

    fn checked(&self) -> Result<(), SourceError> {
        self.version
            .get_or_init(|| {
                let output = self
                    .command(Path::new("."), None)
                    .arg("--version")
                    .output()
                    .map_err(|_| SourceError::GitUnavailable)?;
                let text = String::from_utf8_lossy(&output.stdout);
                match parse_version(&text) {
                    Some(version) if version >= MIN_GIT => Ok(()),
                    _ => Err(SourceError::GitUnavailable),
                }
            })
            .clone()
    }

    fn run(
        &self,
        directory: &Path,
        format: Option<ObjectFormat>,
        args: &[&str],
    ) -> Result<Ran, SourceError> {
        self.checked()?;
        let output = self
            .command(directory, format)
            .args(args)
            .output()
            .map_err(spawn_failure)?;
        Ok(Ran {
            success: output.status.success(),
            stdout: output.stdout,
            stderr: output.stderr,
        })
    }

    fn must(
        &self,
        directory: &Path,
        format: Option<ObjectFormat>,
        args: &[&str],
    ) -> Result<Vec<u8>, SourceError> {
        let ran = self.run(directory, format, args)?;
        if ran.success {
            Ok(ran.stdout)
        } else {
            Err(failed(&ran.stderr))
        }
    }

    fn commit(
        &self,
        directory: &Path,
        format: Option<ObjectFormat>,
        name: &str,
    ) -> Result<Option<ObjectId>, SourceError> {
        let spec = format!("{name}^{{commit}}");
        let ran = self.run(directory, format, &["rev-parse", "-q", "--verify", &spec])?;
        Ok(ran
            .success
            .then(|| ObjectId::parse(trimmed(&ran.stdout)))
            .flatten())
    }

    fn open_now(&self, folder: &Path) -> Result<Opened, SourceError> {
        match std::fs::metadata(folder) {
            Ok(metadata) if metadata.is_dir() => {}
            Ok(_) => return Ok(Opened::FolderMissing),
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Opened::FolderMissing),
            Err(_) => return Ok(Opened::FolderMissing),
        }
        let ran = self.run(
            folder,
            None,
            &["rev-parse", "--show-toplevel", "--show-object-format"],
        )?;
        if !ran.success {
            return Ok(Opened::NotRepository);
        }
        let text = String::from_utf8_lossy(&ran.stdout);
        let mut lines = text.lines();
        let (Some(root), Some(format)) = (lines.next(), lines.next()) else {
            return Err(SourceError::GitFailed("rev-parse answered nothing".into()));
        };
        let format = match format {
            "sha1" => ObjectFormat::Sha1,
            "sha256" => ObjectFormat::Sha256,
            other => return Err(SourceError::GitFailed(format!("object format {other}"))),
        };
        let root = PathBuf::from(root);
        let configured = self.run(
            &root,
            None,
            &["config", "--name-only", "--get-regexp", r"^filter\."],
        )?;
        let drivers = if configured.success {
            filter_drivers(&configured.stdout)
        } else {
            Vec::new()
        };
        self.filters
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(root.clone(), drivers);
        Ok(Opened::Repository(RepositoryRoot { root, format }))
    }

    fn base_now(&self, repository: &RepositoryRoot) -> Result<BaseFacts, SourceError> {
        let root = repository.root.as_path();
        let format = Some(repository.format);
        let name = root
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| root.to_string_lossy().into_owned());
        let branch = self.run(root, format, &["symbolic-ref", "-q", "--short", "HEAD"])?;
        let branch = branch
            .success
            .then(|| trimmed(&branch.stdout).to_owned())
            .filter(|branch| !branch.is_empty());
        let head = self.commit(root, format, "HEAD")?;
        let mut base = None;
        if head.is_some() {
            for name in BASE_REFS {
                if self.commit(root, format, name)?.is_some() {
                    base = Some(name);
                    break;
                }
            }
        }
        let Some(base_ref) = base else {
            return Ok(BaseFacts {
                name,
                branch,
                base_ref: None,
                base_commit: None,
            });
        };
        let merge = self.run(root, format, &["merge-base", "HEAD", base_ref])?;
        let base_commit = merge
            .success
            .then(|| ObjectId::parse(trimmed(&merge.stdout)))
            .flatten();
        let shown = self.run(root, format, &["rev-parse", "--abbrev-ref", base_ref])?;
        let base_ref = shown
            .success
            .then(|| trimmed(&shown.stdout).to_owned())
            .filter(|shown| !shown.is_empty())
            .unwrap_or_else(|| base_ref.to_owned());
        Ok(BaseFacts {
            name,
            branch,
            base_ref: base_commit.as_ref().map(|_| base_ref),
            base_commit,
        })
    }

    fn tracked_now(
        &self,
        repository: &RepositoryRoot,
        base: Option<&ObjectId>,
    ) -> Result<Tracked, SourceError> {
        let against = base.map_or(empty_tree(repository.format), ObjectId::as_str);
        let output = self.must(
            &repository.root,
            Some(repository.format),
            &[
                "diff",
                "--raw",
                "--numstat",
                "-z",
                "--no-abbrev",
                "-M",
                "--find-renames=50%",
                "-l",
                "1000",
                "--no-ext-diff",
                "--no-textconv",
                "--no-color",
                "--ignore-submodules=none",
                against,
                "--",
            ],
        )?;
        parse_diff(&output)
            .ok_or_else(|| SourceError::GitFailed("git diff answered what this cannot read".into()))
    }

    fn untracked_now(
        &self,
        repository: &RepositoryRoot,
        most: usize,
    ) -> Result<Untracked, SourceError> {
        self.checked()?;
        let mut child = self
            .command(&repository.root, Some(repository.format))
            .args(["ls-files", "-o", "--exclude-standard", "-z"])
            .spawn()
            .map_err(spawn_failure)?;
        let mut stdout = child
            .stdout
            .take()
            .ok_or_else(|| SourceError::GitFailed("no output".into()))?;
        let stderr = child.stderr.take().map(|mut pipe| {
            std::thread::spawn(move || {
                let mut bytes = Vec::new();
                let _ = pipe.read_to_end(&mut bytes);
                bytes
            })
        });
        let mut paths = Vec::new();
        let mut more = false;
        let mut left_out = false;
        let mut pending = Vec::new();
        let mut buffer = [0_u8; 64 * 1024];
        'read: loop {
            let read = match stdout.read(&mut buffer) {
                Ok(read) => read,
                Err(error) => {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(SourceError::GitFailed(error.to_string()));
                }
            };
            if read == 0 {
                break;
            }
            pending.extend_from_slice(&buffer[..read]);
            while let Some(end) = pending.iter().position(|byte| *byte == 0) {
                let entry: Vec<u8> = pending.drain(..=end).collect();
                if paths.len() == most {
                    more = true;
                    break 'read;
                }
                let name = &entry[..entry.len() - 1];
                let nested = name.ends_with(b"/");
                let Some(path) = named(name.strip_suffix(b"/").unwrap_or(name)) else {
                    left_out = true;
                    continue;
                };
                let mode = if nested {
                    GITLINK_MODE
                } else {
                    untracked_mode(&repository.root.join(path.as_str()))
                };
                paths.push(UntrackedPath {
                    path,
                    nested_repository: nested,
                    mode,
                });
            }
        }
        if more {
            let _ = child.kill();
        }
        let status = child
            .wait()
            .map_err(|error| SourceError::GitFailed(error.to_string()))?;
        let stderr = stderr
            .and_then(|drain| drain.join().ok())
            .unwrap_or_default();
        if !more && !status.success() {
            return Err(failed(&stderr));
        }
        Ok(Untracked {
            paths,
            more,
            left_out,
        })
    }

    fn worktree_now(
        &self,
        repository: &RepositoryRoot,
        path: &RepoPath,
        most: u64,
    ) -> Result<WorktreeRead, SourceError> {
        let Some((full, metadata)) = inside(repository, path) else {
            return Ok(WorktreeRead::Missing);
        };
        if metadata.file_type().is_symlink() {
            return Ok(match std::fs::read_link(&full) {
                Ok(target) => WorktreeRead::Bytes(link_bytes(target.as_os_str())),
                Err(_) => WorktreeRead::Missing,
            });
        }
        if metadata.is_dir() {
            if std::fs::symlink_metadata(full.join(".git")).is_err() {
                return Ok(WorktreeRead::Missing);
            }
            let ran = self.run(
                &full,
                None,
                &["rev-parse", "-q", "--verify", "HEAD^{commit}"],
            )?;
            return Ok(WorktreeRead::Commit(
                ran.success
                    .then(|| ObjectId::parse(trimmed(&ran.stdout)))
                    .flatten(),
            ));
        }
        if !metadata.is_file() {
            return Ok(WorktreeRead::Missing);
        }
        if metadata.len() > most {
            return Ok(WorktreeRead::TooLarge {
                size: metadata.len(),
                modified: modified_nanos(&metadata),
            });
        }
        let Some(file) = open_file(&full)? else {
            return Ok(WorktreeRead::Missing);
        };
        let mut bytes = Vec::new();
        file.take(most + 1)
            .read_to_end(&mut bytes)
            .map_err(|error| SourceError::GitFailed(error.to_string()))?;
        if bytes.len() as u64 > most {
            return Ok(WorktreeRead::TooLarge {
                size: bytes.len() as u64,
                modified: modified_nanos(&metadata),
            });
        }
        Ok(WorktreeRead::Bytes(bytes))
    }

    fn hash_now(
        &self,
        repository: &RepositoryRoot,
        path: &RepoPath,
    ) -> Result<Option<ObjectId>, SourceError> {
        let Some((full, metadata)) = inside(repository, path) else {
            return Ok(None);
        };
        if metadata.file_type().is_symlink() {
            return Ok(std::fs::read_link(&full).ok().map(|target| {
                nessa_changes::domain::blob_id(repository.format, &link_bytes(target.as_os_str()))
            }));
        }
        if !metadata.is_file() {
            return Ok(None);
        }
        let Some(mut file) = open_file(&full)? else {
            return Ok(None);
        };
        let mut hasher = BlobHasher::new(repository.format, metadata.len());
        let mut buffer = vec![0_u8; 256 * 1024];
        loop {
            let read = file
                .read(&mut buffer)
                .map_err(|error| SourceError::GitFailed(error.to_string()))?;
            if read == 0 {
                break;
            }
            hasher.update(&buffer[..read]);
        }
        Ok(hasher.finish())
    }

    fn blob_now(
        &self,
        repository: &RepositoryRoot,
        id: &ObjectId,
        most: u64,
    ) -> Result<BlobRead, SourceError> {
        self.checked()?;
        let mut child = self
            .command(&repository.root, Some(repository.format))
            .args(["cat-file", "--batch-check=%(objecttype) %(objectsize)"])
            .stdin(Stdio::piped())
            .spawn()
            .map_err(spawn_failure)?;
        if let Some(mut stdin) = child.stdin.take() {
            let _ = stdin.write_all(format!("{id}\n").as_bytes());
        }
        let output = child
            .wait_with_output()
            .map_err(|error| SourceError::GitFailed(error.to_string()))?;
        if !output.status.success() {
            return Err(failed(&output.stderr));
        }
        let text = String::from_utf8_lossy(&output.stdout);
        let mut words = text.split_whitespace();
        let size = match (words.next(), words.next()) {
            (Some("blob"), Some(size)) => size,
            (Some("commit" | "tree" | "tag"), Some(_)) => return Ok(BlobRead::NotBlob),
            _ => return Ok(BlobRead::Missing),
        };
        let size: u64 = size
            .parse()
            .map_err(|_| SourceError::GitFailed("cat-file size".into()))?;
        if size > most {
            return Ok(BlobRead::TooLarge);
        }
        let ran = self.run(
            &repository.root,
            Some(repository.format),
            &["cat-file", "blob", id.as_str()],
        )?;
        Ok(if ran.success {
            BlobRead::Bytes(ran.stdout)
        } else {
            BlobRead::Missing
        })
    }
}

struct Ran {
    success: bool,
    stdout: Vec<u8>,
    stderr: Vec<u8>,
}

/// `path` under the repository's root, with every folder on the way a real
/// folder (never a symlink out of the repository), and what is at its end.
fn inside(repository: &RepositoryRoot, path: &RepoPath) -> Option<(PathBuf, std::fs::Metadata)> {
    let mut full = repository.root.clone();
    let parts: Vec<&str> = path.parts().collect();
    let (last, folders) = parts.split_last()?;
    for part in folders {
        full.push(part);
        match std::fs::symlink_metadata(&full) {
            Ok(metadata) if metadata.is_dir() => {}
            _ => return None,
        }
    }
    full.push(last);
    let metadata = std::fs::symlink_metadata(&full).ok()?;
    Some((full, metadata))
}

/// Opens the regular file at `full` for reading without following a
/// symlink and without waiting on a pipe; `None` when nothing regular is
/// there now. A file that is there and cannot be read fails.
fn open_file(full: &Path) -> Result<Option<std::fs::File>, SourceError> {
    let mut options = std::fs::OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK);
    }
    let file = match options.open(full) {
        Ok(file) => file,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
        Err(error) if is_not_a_file(&error) => return Ok(None),
        Err(error) => {
            return Err(SourceError::GitFailed(format!(
                "{}: {error}",
                full.display()
            )))
        }
    };
    let regular = file
        .metadata()
        .map_err(|error| SourceError::GitFailed(error.to_string()))?
        .is_file();
    Ok(regular.then_some(file))
}

/// A symlink put where a file was, under `O_NOFOLLOW`.
fn is_not_a_file(error: &std::io::Error) -> bool {
    #[cfg(unix)]
    {
        error.raw_os_error() == Some(libc::ELOOP)
    }
    #[cfg(not(unix))]
    {
        let _ = error;
        false
    }
}

/// A git that `checked` found and that then cannot start: the folder it runs
/// in went away, or something else failed. Never `GitUnavailable`, which only
/// `checked` decides.
fn spawn_failure(error: std::io::Error) -> SourceError {
    if error.kind() == ErrorKind::NotFound {
        SourceError::GitFailed("git or the repository's folder is gone".into())
    } else {
        SourceError::GitFailed(error.to_string())
    }
}

fn failed(stderr: &[u8]) -> SourceError {
    let text = String::from_utf8_lossy(stderr);
    SourceError::GitFailed(
        text.lines()
            .next()
            .unwrap_or("git failed")
            .trim()
            .to_owned(),
    )
}

fn trimmed(bytes: &[u8]) -> &str {
    std::str::from_utf8(bytes).unwrap_or("").trim()
}

fn empty_tree(format: ObjectFormat) -> &'static str {
    match format {
        ObjectFormat::Sha1 => SHA1_EMPTY_TREE,
        ObjectFormat::Sha256 => SHA256_EMPTY_TREE,
    }
}

fn parse_version(text: &str) -> Option<(u32, u32)> {
    let number = text.trim().strip_prefix("git version ")?;
    let mut parts = number.split(|c: char| !c.is_ascii_digit());
    Some((parts.next()?.parse().ok()?, parts.next()?.parse().ok()?))
}

#[cfg(unix)]
fn link_bytes(target: &OsStr) -> Vec<u8> {
    use std::os::unix::ffi::OsStrExt;
    target.as_bytes().to_vec()
}

#[cfg(not(unix))]
fn link_bytes(target: &OsStr) -> Vec<u8> {
    target.to_string_lossy().replace('\\', "/").into_bytes()
}

fn modified_nanos(metadata: &std::fs::Metadata) -> u64 {
    metadata
        .modified()
        .ok()
        .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
        .map_or(0, |since| {
            u64::try_from(since.as_nanos()).unwrap_or(u64::MAX)
        })
}

/// The driver names in `git config --name-only --get-regexp ^filter\.`.
fn filter_drivers(output: &[u8]) -> Vec<String> {
    let mut drivers: Vec<String> = String::from_utf8_lossy(output)
        .lines()
        .filter_map(|key| key.strip_prefix("filter."))
        .filter_map(|rest| rest.rsplit_once('.'))
        .map(|(driver, _)| driver.to_owned())
        .collect();
    drivers.sort();
    drivers.dedup();
    drivers
}

/// The mode git would give an untracked file at `path`.
fn untracked_mode(path: &Path) -> u32 {
    let Ok(metadata) = std::fs::symlink_metadata(path) else {
        return 0o100_644;
    };
    if metadata.file_type().is_symlink() {
        return 0o120_000;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if metadata.permissions().mode() & 0o111 != 0 {
            return 0o100_755;
        }
    }
    0o100_644
}

/// The rows of `git diff --raw --numstat -z --no-abbrev`: every raw record
/// first, then every numstat record in the same order. A path `RepoPath`
/// cannot name is left out and said so.
fn parse_diff(output: &[u8]) -> Option<Tracked> {
    let mut tokens = output.split(|byte| *byte == 0).peekable();
    struct Raw {
        old_mode: u32,
        new_mode: u32,
        old_blob: Option<ObjectId>,
        status: char,
        old_path: Option<RepoPath>,
        path: Option<RepoPath>,
    }
    let mut raws = Vec::new();
    while tokens.peek().is_some_and(|token| token.starts_with(b":")) {
        let header = std::str::from_utf8(tokens.next()?).ok()?;
        let fields: Vec<&str> = header[1..].split(' ').collect();
        let [old_mode, new_mode, old_sha, _, status] = fields[..] else {
            return None;
        };
        let mode = |text: &str| u32::from_str_radix(text, 8).ok();
        let status = status.chars().next()?;
        let first = named(tokens.next()?);
        let (old_path, path) = if matches!(status, 'R' | 'C') {
            let second = named(tokens.next()?);
            let both = first.is_some();
            (first, second.filter(|_| both))
        } else {
            (None, first)
        };
        raws.push(Raw {
            old_mode: mode(old_mode)?,
            new_mode: mode(new_mode)?,
            old_blob: ObjectId::parse(old_sha).filter(|id| !id.is_null()),
            status,
            old_path,
            path,
        });
    }
    let mut rows = Vec::with_capacity(raws.len());
    let mut left_out = false;
    for raw in raws {
        let mut fields = tokens.next()?.splitn(3, |byte| *byte == b'\t');
        let added = std::str::from_utf8(fields.next()?).ok()?;
        let deleted = std::str::from_utf8(fields.next()?).ok()?;
        let rest = fields.next()?;
        if rest.is_empty() {
            tokens.next()?;
            tokens.next()?;
        }
        let Some(path) = raw.path else {
            left_out = true;
            continue;
        };
        let binary = added == "-" && deleted == "-";
        let count = |text: &str| {
            if text == "-" {
                Some(0)
            } else {
                text.parse().ok()
            }
        };
        let kind = if raw.status == 'D' {
            WorktreeKind::Deleted
        } else if raw.new_mode == GITLINK_MODE {
            WorktreeKind::Gitlink
        } else {
            WorktreeKind::File
        };
        let status = match raw.status {
            'A' => ChangedStatus::Added,
            'D' => ChangedStatus::Deleted,
            'R' => ChangedStatus::Renamed,
            'C' => ChangedStatus::Added,
            _ => ChangedStatus::Modified,
        };
        rows.push(TrackedRow {
            path,
            old_path: if status == ChangedStatus::Renamed {
                raw.old_path
            } else {
                None
            },
            old_mode: raw.old_mode,
            new_mode: raw.new_mode,
            status,
            additions: count(added)?,
            deletions: count(deleted)?,
            binary,
            old_blob: raw.old_blob,
            kind,
        });
    }
    Some(Tracked { rows, left_out })
}

fn named(bytes: &[u8]) -> Option<RepoPath> {
    RepoPath::parse(std::str::from_utf8(bytes).ok()?)
}

async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, SourceError> + Send + 'static,
) -> Result<T, SourceError> {
    tokio::task::spawn_blocking(work)
        .await
        .map_err(|_| SourceError::GitFailed("the git reader stopped".into()))?
}

impl RepositoryReader for GitRepositoryReader {
    fn open<'a>(&'a self, folder: &'a Path) -> ChangesFuture<'a, Opened> {
        let (reader, folder) = (self.0.clone(), folder.to_path_buf());
        Box::pin(blocking(move || reader.open_now(&folder)))
    }

    fn base<'a>(&'a self, repository: &'a RepositoryRoot) -> ChangesFuture<'a, BaseFacts> {
        let (reader, repository) = (self.0.clone(), repository.clone());
        Box::pin(blocking(move || reader.base_now(&repository)))
    }

    fn tracked<'a>(
        &'a self,
        repository: &'a RepositoryRoot,
        base: Option<&'a ObjectId>,
    ) -> ChangesFuture<'a, Tracked> {
        let (reader, repository, base) = (self.0.clone(), repository.clone(), base.cloned());
        Box::pin(blocking(move || {
            reader.tracked_now(&repository, base.as_ref())
        }))
    }

    fn untracked<'a>(
        &'a self,
        repository: &'a RepositoryRoot,
        most: usize,
    ) -> ChangesFuture<'a, Untracked> {
        let (reader, repository) = (self.0.clone(), repository.clone());
        Box::pin(blocking(move || reader.untracked_now(&repository, most)))
    }

    fn worktree<'a>(
        &'a self,
        repository: &'a RepositoryRoot,
        path: &'a RepoPath,
        most: u64,
    ) -> ChangesFuture<'a, WorktreeRead> {
        let (reader, repository, path) = (self.0.clone(), repository.clone(), path.clone());
        Box::pin(blocking(move || {
            reader.worktree_now(&repository, &path, most)
        }))
    }

    fn hash<'a>(
        &'a self,
        repository: &'a RepositoryRoot,
        path: &'a RepoPath,
    ) -> ChangesFuture<'a, Option<ObjectId>> {
        let (reader, repository, path) = (self.0.clone(), repository.clone(), path.clone());
        Box::pin(blocking(move || reader.hash_now(&repository, &path)))
    }

    fn blob<'a>(
        &'a self,
        repository: &'a RepositoryRoot,
        id: &'a ObjectId,
        most: u64,
    ) -> ChangesFuture<'a, BlobRead> {
        let (reader, repository, id) = (self.0.clone(), repository.clone(), id.clone());
        Box::pin(blocking(move || reader.blob_now(&repository, &id, most)))
    }
}

#[cfg(test)]
#[path = "../tests/reader.rs"]
mod tests;
