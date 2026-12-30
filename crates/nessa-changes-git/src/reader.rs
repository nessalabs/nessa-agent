#![allow(clippy::disallowed_types)]

use nessa_changes::application::{
    BaseFacts, BlobRead, ChangesFuture, Opened, RepositoryReader, RepositoryRoot, SourceError,
    Tracked, TrackedRow, Untracked, UntrackedPath, WorktreeKind, WorktreeRead,
};
use nessa_changes::domain::{
    github_repository, keeps_branches_under_their_names, sends_only_what_is_named, BlobHasher,
    ChangedStatus, ObjectFormat, ObjectId, Push, PushCommand, PushDestination, PushSource,
    PushedCommit, RepoPath, GITLINK_MODE, MAX_PUSHED_COMMITS,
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
const MAX_GITHUB_NAME_BYTES: usize = 256;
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

#[derive(Clone)]
pub struct GitRepositoryReader(pub(crate) Arc<Git>);

struct Pushing {
    remote: String,
    from: String,
    to: PushDestination,
}

pub(crate) struct Git {
    program: PathBuf,
    version: OnceLock<Result<(), SourceError>>,
    filters: Mutex<HashMap<PathBuf, Vec<String>>>,
}

impl GitRepositoryReader {
    pub fn new(program: impl Into<PathBuf>) -> Self {
        Self(Arc::new(Git {
            program: program.into(),
            version: OnceLock::new(),
            filters: Mutex::new(HashMap::new()),
        }))
    }
}

impl Git {
    pub(crate) fn command(&self, directory: &Path, format: Option<ObjectFormat>) -> Command {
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

    pub(crate) fn checked(&self) -> Result<(), SourceError> {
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

    pub(crate) fn run(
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

    pub(crate) fn open_now(&self, folder: &Path) -> Result<Opened, SourceError> {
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

    pub(crate) fn current_branch(
        &self,
        folder: &Path,
        format: Option<ObjectFormat>,
    ) -> Result<Option<String>, SourceError> {
        let ran = self.run(folder, format, &["symbolic-ref", "-q", "HEAD"])?;
        Ok(trimmed(&ran.stdout)
            .strip_prefix("refs/heads/")
            .filter(|_| ran.success)
            .map(str::to_owned))
    }

    fn base_now(&self, repository: &RepositoryRoot) -> Result<BaseFacts, SourceError> {
        let root = repository.root.as_path();
        let format = Some(repository.format);
        let name = root
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| root.to_string_lossy().into_owned());
        let branch = self.current_branch(root, format)?;
        let github = self
            .remotes_now(root, branch.as_deref())
            .unwrap_or_default()
            .iter()
            .find_map(|address| github_repository(address))
            .filter(|repository| repository.len() <= MAX_GITHUB_NAME_BYTES);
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
                github,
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
            github,
        })
    }

    pub(crate) fn remotes_now(
        &self,
        folder: &Path,
        branch: Option<&str>,
    ) -> Result<Vec<String>, SourceError> {
        let of_branch = match branch {
            Some(branch) => {
                let key = format!("branch.{branch}.remote");
                let ran = self.run(folder, None, &["config", "--get", &key])?;
                ran.success.then(|| trimmed(&ran.stdout).to_owned())
            }
            None => None,
        };
        let ran = self.run(folder, None, &["remote", "-v"])?;
        if !ran.success {
            return Err(SourceError::GitFailed("git remote failed".to_owned()));
        }
        let told = String::from_utf8_lossy(&ran.stdout);
        let mut remotes: Vec<(&str, &str)> = told
            .lines()
            .filter_map(|line| line.rsplit_once(" (fetch)")?.0.split_once('\t'))
            .collect();
        remotes.sort_by_key(|(name, _)| match *name {
            name if of_branch.as_deref() == Some(name) => 0,
            "origin" => 1,
            _ => 2,
        });
        Ok(remotes
            .into_iter()
            .map(|(_, address)| address.to_owned())
            .collect())
    }

    fn as_the_person_runs_it(
        &self,
        repository: &RepositoryRoot,
        args: &[&str],
    ) -> Result<String, SourceError> {
        let output = self
            .command(&repository.root, None)
            .env_remove("GIT_CONFIG_NOSYSTEM")
            .args(args)
            .output()
            .map_err(spawn_failure)?;
        if !output.status.success() {
            return Err(failed(&output.stderr));
        }
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    }

    fn settings(&self, repository: &RepositoryRoot) -> Result<Vec<(String, String)>, SourceError> {
        let listed = self.as_the_person_runs_it(repository, &["config", "--null", "--list"])?;
        let entries = listed.split('\0').filter(|entry| !entry.is_empty());
        Ok(entries
            .map(|entry| entry.split_once('\n').unwrap_or((entry, "true")))
            .map(|(key, value)| (key.to_owned(), value.to_owned()))
            .collect())
    }

    fn goes_where_it_comes_from(
        &self,
        repository: &RepositoryRoot,
        remote: &str,
    ) -> Result<bool, SourceError> {
        let url = |args: &[&str]| self.as_the_person_runs_it(repository, args);
        let from = url(&["remote", "get-url", "--all", remote])?;
        let to = url(&["remote", "get-url", "--push", "--all", remote])?;
        Ok(from == to && to.lines().count() == 1)
    }

    fn configured_push(
        &self,
        repository: &RepositoryRoot,
        named: Option<&str>,
    ) -> Result<Option<Pushing>, SourceError> {
        let Some(from) = self.current_branch(&repository.root, Some(repository.format))? else {
            return Ok(None);
        };
        let text = self.as_the_person_runs_it(
            repository,
            &[
                "for-each-ref",
                "--format=%(push:remotename)%00%(push)",
                &format!("refs/heads/{from}"),
            ],
        )?;
        let Some((remote, tracking)) = text
            .lines()
            .next()
            .and_then(|line| line.trim_end().split_once('\0'))
        else {
            return Ok(None);
        };
        let to = tracking
            .strip_prefix("refs/remotes/")
            .and_then(|rest| rest.strip_prefix(remote))
            .and_then(|rest| rest.strip_prefix('/'));
        Ok(to
            .filter(|_| named.is_none_or(|named| named == remote))
            .map(|to| Pushing {
                remote: remote.to_owned(),
                to: PushDestination::Branch(to.to_owned()),
                from,
            }))
    }

    fn is_branch_name(&self, repository: &RepositoryRoot, name: &str) -> Result<bool, SourceError> {
        let name = format!("refs/heads/{name}");
        let ran = self.run(&repository.root, None, &["check-ref-format", &name])?;
        Ok(ran.success)
    }

    fn has_tag(&self, repository: &RepositoryRoot, name: &str) -> Result<bool, SourceError> {
        let tag = format!("refs/tags/{name}");
        let asked = ["show-ref", "--verify", "--quiet", &tag];
        Ok(self.run(&repository.root, None, &asked)?.success)
    }

    fn known_of(&self, repository: &RepositoryRoot, remote: &str) -> Result<Vec<u8>, SourceError> {
        let kept = format!("refs/remotes/{remote}/");
        let asked = ["for-each-ref", "--format=%(objectname) %(refname)", &kept];
        self.must(&repository.root, Some(repository.format), &asked)
    }

    fn named_push(
        &self,
        repository: &RepositoryRoot,
        remote: &str,
        from: &PushSource,
        to: Option<&PushDestination>,
        settings: &[(String, String)],
    ) -> Result<Option<Pushing>, SourceError> {
        let remotes = self.as_the_person_runs_it(repository, &["remote"])?;
        if !remotes.lines().any(|known| known == remote) {
            return Ok(None);
        }
        let follows = |(key, value): &(String, String)| {
            key == "push.default" && matches!(value.as_str(), "upstream" | "tracking")
        };
        if to.is_none() && settings.iter().any(follows) {
            return Ok(None);
        }
        if let PushSource::Branch(name) = from {
            if !self.is_branch_name(repository, name)? || self.has_tag(repository, name)? {
                return Ok(None);
            }
        }
        if let Some(to) = to {
            if !self.is_branch_name(repository, to.name())? {
                return Ok(None);
            }
        }
        let from = match from {
            PushSource::Head => self.current_branch(&repository.root, Some(repository.format))?,
            PushSource::Branch(name) => Some(name.clone()),
        };
        Ok(from.map(|from| Pushing {
            remote: remote.to_owned(),
            to: to.cloned().unwrap_or(PushDestination::Branch(from.clone())),
            from,
        }))
    }

    fn push_now(
        &self,
        repository: &RepositoryRoot,
        command: &PushCommand,
    ) -> Result<Option<Push>, SourceError> {
        let settings = self.settings(repository)?;
        let pushing = match command {
            PushCommand::AsConfigured { remote } => {
                self.configured_push(repository, remote.as_deref())?
            }
            PushCommand::Named { remote, from, to } => {
                self.named_push(repository, remote, from, to.as_ref(), &settings)?
            }
        };
        let Some(Pushing { remote, from, to }) = pushing else {
            return Ok(None);
        };
        let (root, format) = (repository.root.as_path(), Some(repository.format));
        let Some(tip) = self.commit(root, format, &format!("refs/heads/{from}"))? else {
            return Ok(None);
        };
        if !sends_only_what_is_named(&settings, &remote)
            || !keeps_branches_under_their_names(&settings, &remote)
            || !self.goes_where_it_comes_from(repository, &remote)?
        {
            return Ok(None);
        }
        let known = self.known_of(repository, &remote)?;
        let count = |tip: &str, without: &str| {
            let counted = self.must(
                root,
                format,
                &[
                    "--no-replace-objects",
                    "rev-list",
                    "--count",
                    tip,
                    "--not",
                    without,
                ],
            )?;
            trimmed(&counted)
                .parse::<u64>()
                .map_err(|_| SourceError::GitFailed("rev-list answered no count".into()))
        };
        let branch = to.name();
        let there = self.commit(root, format, &format!("refs/remotes/{remote}/{branch}"))?;
        if let PushDestination::BranchOrTag(name) = &to {
            if there.is_none() || self.has_tag(repository, name)? {
                return Ok(None);
            }
        }
        let already_there = match &there {
            Some(there) if count(there.as_str(), tip.as_str())? > 0 => return Ok(None),
            Some(there) => there.as_str().to_owned(),
            None => format!("--remotes={remote}"),
        };
        let total = count(tip.as_str(), &already_there)?;
        let logged = self.must(
            root,
            format,
            &[
                "--no-replace-objects",
                "log",
                "-z",
                "--encoding=UTF-8",
                "--no-show-signature",
                "--no-color",
                &format!("--max-count={MAX_PUSHED_COMMITS}"),
                "--format=%H %s",
                tip.as_str(),
                "--not",
                &already_there,
            ],
        )?;
        let commits = logged
            .split(|byte| *byte == 0)
            .filter(|entry| !entry.is_empty())
            .map(|entry| {
                let text = String::from_utf8_lossy(entry);
                let (id, title) = text.split_once(' ')?;
                Some(PushedCommit::new(ObjectId::parse(id)?, title))
            })
            .collect::<Option<Vec<_>>>()
            .ok_or_else(|| {
                SourceError::GitFailed("git log answered what this cannot read".into())
            })?;
        let more = total.saturating_sub(commits.len() as u64);
        if self.known_of(repository, &remote)? != known {
            return Ok(None);
        }
        Ok(Some(Push {
            remote,
            branch: to.name().to_owned(),
            commits,
            more,
        }))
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

pub(crate) struct Ran {
    pub(crate) success: bool,
    pub(crate) stdout: Vec<u8>,
    stderr: Vec<u8>,
}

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

pub(crate) fn open_file(full: &Path) -> Result<Option<std::fs::File>, SourceError> {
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

pub(crate) fn trimmed(bytes: &[u8]) -> &str {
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

pub(crate) fn modified_nanos(metadata: &std::fs::Metadata) -> u64 {
    metadata
        .modified()
        .ok()
        .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
        .map_or(0, |since| {
            u64::try_from(since.as_nanos()).unwrap_or(u64::MAX)
        })
}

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
    fn resolve<'a>(&'a self, folder: &'a Path) -> ChangesFuture<'a, Option<PathBuf>> {
        let folder = folder.to_path_buf();
        Box::pin(blocking(move || Ok(std::fs::canonicalize(folder).ok())))
    }

    fn open<'a>(&'a self, folder: &'a Path) -> ChangesFuture<'a, Opened> {
        let (reader, folder) = (self.0.clone(), folder.to_path_buf());
        Box::pin(blocking(move || reader.open_now(&folder)))
    }

    fn base<'a>(&'a self, repository: &'a RepositoryRoot) -> ChangesFuture<'a, BaseFacts> {
        let (reader, repository) = (self.0.clone(), repository.clone());
        Box::pin(blocking(move || reader.base_now(&repository)))
    }

    fn push<'a>(
        &'a self,
        repository: &'a RepositoryRoot,
        command: &'a PushCommand,
    ) -> ChangesFuture<'a, Option<Push>> {
        let (reader, repository, command) = (self.0.clone(), repository.clone(), command.clone());
        Box::pin(blocking(move || reader.push_now(&repository, &command)))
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
