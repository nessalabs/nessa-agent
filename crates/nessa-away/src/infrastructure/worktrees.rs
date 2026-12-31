mod databases;
mod removed;
mod same_files;
mod shared_files;
mod sizes;
mod work;

use crate::{
    application::{in_time, Cleared, DroppedBranch, Filling, HeldWork, Holds, Project, Worktrees},
    domain::AwayError,
};
use async_trait::async_trait;
use databases::put_env_beside;
use nessa_databases_core::is_env;
use nessa_timer::clock;
use shared_files::{converted, one_a_line, same_files, share_file, GivenUp, Sharing, CONVERSIONS};
use std::{
    ffi::{OsStr, OsString},
    io::{ErrorKind, Read, Seek, Write},
    path::{Path, PathBuf},
    process::{Output, Stdio},
};
use workspace_sdk::moving::ignored_secrets;

pub use shared_files::ShareFile;

pub struct GitWorktrees {
    program: OsString,
    share: ShareFile,
    dropping: tokio::sync::Mutex<()>,
}

const AT_REST: [&str; 16] = [
    "COMMIT_EDITMSG",
    "FETCH_HEAD",
    "HEAD",
    "MERGE_RR",
    "ORIG_HEAD",
    "REBASE_HEAD",
    "TAG_EDITMSG",
    "commondir",
    "config.worktree",
    "gitdir",
    "index",
    "info",
    "locked",
    "logs",
    "refs",
    "reftable",
];

#[derive(Default)]
struct Listed {
    hides_changes: bool,
    fills_a_submodule: bool,
}

fn unless_absent<T>(looked: std::io::Result<T>) -> Result<Option<T>, AwayError> {
    match looked {
        Ok(found) => Ok(Some(found)),
        Err(error) if matches!(error.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory) => {
            Ok(None)
        }
        Err(error) => Err(git_failed(error)),
    }
}

fn keeps_time(from: &Path, to: &Path) -> std::io::Result<()> {
    let changed = from.metadata()?.modified()?;
    std::fs::File::options()
        .write(true)
        .open(to)?
        .set_modified(changed)
}

fn is_folder(place: &Path) -> Result<bool, AwayError> {
    let found = unless_absent(place.metadata())?;
    Ok(found.is_some_and(|there| there.is_dir()))
}

fn has_repository_inside(folder: &Path) -> std::io::Result<bool> {
    let mut waiting = vec![folder.to_owned()];
    while let Some(place) = waiting.pop() {
        let (mut has_head, mut has_objects) = (false, false);
        for entry in std::fs::read_dir(&place)? {
            let entry = entry?;
            let name = entry.file_name();
            if name == ".git" && place != folder {
                return Ok(true);
            }
            has_head |= name == "HEAD";
            if entry.file_type()?.is_dir() {
                has_objects |= name == "objects";
                waiting.push(entry.path());
            }
        }
        if has_head && has_objects {
            return Ok(true);
        }
    }
    Ok(false)
}

impl Default for GitWorktrees {
    fn default() -> Self {
        Self {
            program: "git".into(),
            share: share_file,
            dropping: tokio::sync::Mutex::default(),
        }
    }
}

fn git_failed(error: impl ToString) -> AwayError {
    AwayError::Git(error.to_string())
}

fn refused(said: &[u8]) -> AwayError {
    let said = String::from_utf8_lossy(said);
    let last = said.lines().rfind(|line| !line.trim().is_empty());
    AwayError::Git(last.unwrap_or("it failed").to_owned())
}

fn said(ran: std::io::Result<Output>) -> Result<String, AwayError> {
    let ran = ran.map_err(git_failed)?;
    if !ran.status.success() {
        return Err(refused(&ran.stderr));
    }
    Ok(String::from_utf8_lossy(&ran.stdout).trim_end().to_owned())
}

fn words<const N: usize>(words: [&str; N]) -> Vec<OsString> {
    words.iter().map(OsString::from).collect()
}

const SEARCH_ENDS: &str = "GIT_CEILING_DIRECTORIES";

impl GitWorktrees {
    pub fn running(program: impl Into<OsString>) -> Self {
        Self {
            program: program.into(),
            ..Self::default()
        }
    }

    pub fn sharing_by(mut self, share: ShareFile) -> Self {
        self.share = share;
        self
    }

    #[allow(clippy::disallowed_types)]
    fn git(&self, at: &Path) -> tokio::process::Command {
        let mut command = tokio::process::Command::new(&self.program);
        for (name, _) in std::env::vars_os() {
            if name != SEARCH_ENDS && name.as_encoded_bytes().starts_with(b"GIT_") {
                command.env_remove(name);
            }
        }
        command
            .env("GIT_TERMINAL_PROMPT", "0")
            .env("GIT_OPTIONAL_LOCKS", "0")
            .env("LC_ALL", "C")
            .args([
                "-c",
                "core.hooksPath=/dev/null",
                "-c",
                "core.fsmonitor=false",
                "-c",
                "status.showUntrackedFiles=all",
            ])
            .current_dir(at)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        command
    }

    async fn run(
        &self,
        at: &Path,
        index: Option<&Path>,
        args: Vec<OsString>,
    ) -> Result<String, AwayError> {
        let mut command = self.git(at);
        if let Some(index) = index {
            command.env("GIT_INDEX_FILE", index);
        }
        said(command.args(args).output().await)
    }

    async fn git_at_work(&self, folder: &Path) -> Result<Option<HeldWork>, AwayError> {
        let state = self
            .run(folder, None, words(["rev-parse", "--absolute-git-dir"]))
            .await?;
        for entry in std::fs::read_dir(state).map_err(git_failed)? {
            let entry = entry.map_err(git_failed)?;
            let name = entry.file_name();
            let name = name.to_string_lossy();
            if name == "modules" {
                return Ok(Some(HeldWork::OtherRepository));
            }
            if !AT_REST.contains(&name.as_ref())
                && !name.starts_with("sharedindex.")
                && !name.starts_with("fsmonitor--daemon")
                && !name.ends_with(".lock")
            {
                return Ok(Some(HeldWork::GitAtWork));
            }
        }
        let own = ["for-each-ref", "--count=1", "refs/worktree"];
        let own = self.run(folder, None, words(own)).await?;
        Ok((!own.is_empty()).then_some(HeldWork::GitAtWork))
    }

    async fn listed(&self, folder: &Path) -> Result<Listed, AwayError> {
        let listed = words(["ls-files", "-v", "--stage", "-z"]);
        let listed = self.run(folder, None, listed).await?;
        let mut found = Listed::default();
        for entry in listed.split('\0') {
            let Some((facts, path)) = entry.split_once('\t') else {
                continue;
            };
            let is_unwatched = facts.starts_with(|tag: char| tag == 'S' || tag.is_lowercase());
            let is_readable = !path.contains(char::REPLACEMENT_CHARACTER);
            let place = folder.join(path);
            found.hides_changes |= is_unwatched
                && (!is_readable || unless_absent(place.symlink_metadata())?.is_some());
            if facts[1..].starts_with(" 160000 ") {
                found.fills_a_submodule |= !is_readable
                    || unless_absent(std::fs::read_dir(place))?
                        .is_some_and(|mut entries| entries.next().is_some());
            }
        }
        Ok(found)
    }

    async fn not_readable_whole(&self, folder: &Path) -> Result<Option<HeldWork>, AwayError> {
        if folder.join(".git").symlink_metadata().is_err() {
            return Ok(Some(HeldWork::NotWhole));
        }
        if let Some(work) = self.git_at_work(folder).await? {
            return Ok(Some(work));
        }
        let place = folder.to_owned();
        let looked = tokio::task::spawn_blocking(move || has_repository_inside(&place))
            .await
            .map_err(git_failed)?;
        match looked {
            Ok(false) => {}
            Ok(true) => return Ok(Some(HeldWork::OtherRepository)),
            Err(error) => {
                tracing::warn!(%error, "a part of a chat's own copy can't be read");
                return Ok(Some(HeldWork::NotWhole));
            }
        }
        let listed = self.listed(folder).await?;
        Ok(listed
            .fills_a_submodule
            .then_some(HeldWork::OtherRepository))
    }

    async fn clears(&self, home: &Path, folder: &Path) -> Result<(), AwayError> {
        let force = OsStr::new("--force");
        let gone = [force, force, folder.as_os_str()];
        if let Err(error) = self.run(home, None, worktree("remove", &gone)).await {
            tracing::warn!(%error, "git doesn't know the folder of a half made place");
        }
        if unless_absent(folder.symlink_metadata())?.is_some() {
            std::fs::remove_dir_all(folder).map_err(git_failed)?;
        }
        Ok(())
    }

    async fn as_it_is(&self, project: &Path) -> Result<String, AwayError> {
        let scratch = tempfile::tempdir().map_err(git_failed)?;
        let index = self.index_in(project, scratch.path()).await?;
        self.everything(project, &index).await
    }

    async fn everything(&self, project: &Path, index: &Path) -> Result<String, AwayError> {
        self.run(project, Some(index), words(["add", "--all", "--", ":/"]))
            .await?;
        self.run(project, Some(index), words(["write-tree"])).await
    }

    async fn index_in(&self, project: &Path, scratch: &Path) -> Result<PathBuf, AwayError> {
        let own = self
            .run(project, None, words(["rev-parse", "--git-path", "index"]))
            .await?;
        let (own, index) = (project.join(own), scratch.join("index"));
        match std::fs::copy(&own, &index) {
            Ok(_) => keeps_time(&own, &index).map_err(git_failed)?,
            Err(error) if error.kind() == ErrorKind::NotFound => {
                self.run(project, Some(&index), words(["read-tree", "HEAD"]))
                    .await?;
            }
            Err(error) => return Err(git_failed(error)),
        }
        Ok(index)
    }

    async fn ignored_there(
        &self,
        folder: &Path,
        paths: &[String],
    ) -> Result<Vec<String>, AwayError> {
        let mut asked = tempfile::tempfile().map_err(git_failed)?;
        for path in paths {
            write!(asked, "./{path}\0").map_err(git_failed)?;
        }
        asked.rewind().map_err(git_failed)?;
        let ran = self
            .git(folder)
            .args(["-c", "core.excludesFile="])
            .args(["check-ignore", "-z", "--stdin"])
            .stdin(asked)
            .output()
            .await
            .map_err(git_failed)?;
        if !matches!(ran.status.code(), Some(0 | 1)) {
            return Err(refused(&ran.stderr));
        }
        let ignored = String::from_utf8_lossy(&ran.stdout);
        let ignored = ignored
            .split('\0')
            .filter_map(|path| path.strip_prefix("./"));
        Ok(ignored.map(str::to_owned).collect())
    }

    async fn answers(&self, at: &Path, args: &[&str]) -> Result<Option<String>, AwayError> {
        let ran = self.git(at).args(args).output().await.map_err(git_failed)?;
        match ran.status.code() {
            Some(0) => Ok(Some(
                String::from_utf8_lossy(&ran.stdout).trim_end().to_owned(),
            )),
            Some(1) => Ok(None),
            _ => Err(refused(&ran.stderr)),
        }
    }

    async fn add(
        &self,
        project: &Path,
        folder: &Path,
        branch: &str,
        from: &str,
        until: Option<clock::Instant>,
        shares: bool,
    ) -> Result<(), AwayError> {
        if let Some(parent) = folder.parent() {
            nessa_local_storage::create_directory(parent).map_err(git_failed)?;
        }
        let new = [
            OsStr::new("--quiet"),
            OsStr::new("--no-track"),
            OsStr::new("--no-checkout"),
            OsStr::new("-b"),
            OsStr::new(branch),
            folder.as_os_str(),
            OsStr::new(from),
        ];
        let adds = worktree("add", &new);
        self.run_until(until, project, &adds).await?;
        if shares {
            if let Err(error) = self.share_files(project, folder, until).await {
                tracing::debug!(%error, "Git writes the files of a new worktree itself");
            }
        }
        let fills = words(["reset", "--quiet", "--hard", "--no-recurse-submodules"]);
        self.run_until(until, folder, &fills).await.map(|_| ())
    }

    async fn share_files(
        &self,
        project: &Path,
        folder: &Path,
        until: Option<clock::Instant>,
    ) -> Result<(), AwayError> {
        if self.converts_every_file(folder, until).await? {
            return Ok(());
        }
        let reads = words(["read-tree", "HEAD"]);
        self.run_until(until, folder, &reads).await?;
        let listed = words(["ls-files", "--stage", "-z"]);
        let there = self.run_until(until, project, &listed).await?;
        let wanted = self.run_until(until, folder, &listed).await?;
        let mut files = same_files(&there, &wanted);
        let mut asks = words(["check-attr", "--cached", "-z", "--stdin"]);
        asks.extend(words(CONVERSIONS));
        let paths = one_a_line(&files, 0);
        let converted = converted(&self.told(until, folder, &asks, &paths).await?);
        files.retain(|file| !converted.contains(&file.path));
        let given_up = GivenUp::default();
        let sharing = Sharing {
            project: project.to_owned(),
            folder: folder.to_owned(),
            files,
            share: self.share,
            until,
            given_up: given_up.0.clone(),
        };
        let shared = tokio::task::spawn_blocking(move || sharing.run())
            .await
            .map_err(git_failed)?
            .map_err(git_failed)?;
        if shared.is_empty() {
            return Ok(());
        }
        let hashes = words(["hash-object", "--no-filters", "--stdin-paths"]);
        let paths = one_a_line(&shared, b'\n');
        let blobs = self.told(until, folder, &hashes, &paths).await?;
        let mut blobs = blobs.split(|byte| *byte == b'\n');
        for file in shared {
            if blobs.next() != Some(&file.blob) {
                std::fs::remove_file(folder.join(&file.path)).map_err(git_failed)?;
            }
        }
        let checks = words(["update-index", "-q", "--refresh"]);
        self.run_until(until, folder, &checks).await.map(|_| ())
    }

    async fn converts_every_file(
        &self,
        folder: &Path,
        until: Option<clock::Instant>,
    ) -> Result<bool, AwayError> {
        for (name, plain) in [
            ("core.autocrlf", ["false", "input"]),
            ("core.eol", ["lf", "native"]),
        ] {
            let asks = words(["config", "--default", plain[0], "--get", name]);
            let said = self.run_until(until, folder, &asks).await?;
            let said = String::from_utf8_lossy(&said).trim().to_lowercase();
            if !plain.contains(&&*said) {
                return Ok(true);
            }
        }
        Ok(false)
    }

    async fn run_until(
        &self,
        until: Option<clock::Instant>,
        at: &Path,
        args: &[OsString],
    ) -> Result<Vec<u8>, AwayError> {
        self.told(until, at, args, b"").await
    }

    async fn told(
        &self,
        until: Option<clock::Instant>,
        at: &Path,
        args: &[OsString],
        input: &[u8],
    ) -> Result<Vec<u8>, AwayError> {
        let mut asked = tempfile::tempfile().map_err(git_failed)?;
        asked.write_all(input).map_err(git_failed)?;
        asked.rewind().map_err(git_failed)?;
        let mut told = tempfile::tempfile().map_err(git_failed)?;
        let mut why = tempfile::tempfile().map_err(git_failed)?;
        let mut runs = self
            .git(at)
            .args(args)
            .stdin(asked)
            .stdout(told.try_clone().map_err(git_failed)?)
            .stderr(why.try_clone().map_err(git_failed)?)
            .spawn()
            .map_err(git_failed)?;
        let ended = match in_time(until, async { runs.wait().await.map_err(git_failed) }).await {
            Ok(ended) => ended,
            Err(error) => {
                runs.kill().await.map_err(git_failed)?;
                return Err(error);
            }
        };
        let from = if ended.success() { &mut told } else { &mut why };
        let mut said = Vec::new();
        from.rewind().map_err(git_failed)?;
        from.read_to_end(&mut said).map_err(git_failed)?;
        if ended.success() {
            Ok(said)
        } else {
            Err(refused(&said))
        }
    }

    async fn secrets_missing(
        &self,
        project: &Path,
        folder: &Path,
    ) -> Result<Vec<String>, AwayError> {
        let from = project.to_owned();
        let secrets = tokio::task::spawn_blocking(move || ignored_secrets(&from))
            .await
            .map_err(git_failed)?
            .map_err(git_failed)?;
        self.ignored_there(folder, &secrets).await
    }

    async fn fill(&self, folder: &Path, tree: &str) -> Result<(), AwayError> {
        self.run(folder, None, words(["read-tree", "--reset", "-u", tree]))
            .await?;
        self.run(folder, None, words(["reset", "--quiet", "--mixed", "HEAD"]))
            .await
            .map(|_| ())
    }
}

fn place_in(folder: &Path, path: &str) -> Result<PathBuf, AwayError> {
    let failed = |error: std::io::Error| AwayError::Files(format!("{path}: {error}"));
    let mut target = folder.to_owned();
    let mut parts = Path::new(path).components().peekable();
    while let Some(part) = parts.next() {
        target.push(part);
        let is_folder = parts.peek().is_some();
        match std::fs::symlink_metadata(&target) {
            Ok(there) if is_folder && there.is_dir() => {}
            Ok(_) => return Err(failed(ErrorKind::AlreadyExists.into())),
            Err(error) if error.kind() != ErrorKind::NotFound => return Err(failed(error)),
            Err(_) if is_folder => std::fs::create_dir(&target).map_err(failed)?,
            Err(_) => {}
        }
    }
    Ok(target)
}

fn put_beside(project: &Path, folder: &Path, path: &str) -> Result<Option<PathBuf>, AwayError> {
    let place = place_in(folder, path)?;
    match std::fs::copy(project.join(path), &place) {
        Ok(_) => Ok(Some(place)),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        Err(error) => Err(AwayError::Files(format!("{path}: {error}"))),
    }
}

fn worktree(verb: &str, rest: &[&OsStr]) -> Vec<OsString> {
    ["worktree".into(), verb.into()]
        .into_iter()
        .chain(rest.iter().map(|word| (*word).to_owned()))
        .collect()
}

#[async_trait]
impl Worktrees for GitWorktrees {
    async fn holds(&self, project: &Path, branch: &str) -> Result<Holds, AwayError> {
        let named = format!("refs/heads/{branch}");
        let listed = words(["ls-tree", "-r", "-l", "-z", "--full-tree", &named]);
        let mut looks = self.git(project);
        looks.env("GIT_NO_LAZY_FETCH", "1").args(listed);
        let listed = said(looks.output().await)?;
        let mut holds = Holds::default();
        for entry in listed.split('\0').filter(|entry| !entry.is_empty()) {
            holds.files += 1;
            holds.has_submodules |= entry.starts_with("160000 ");
            let facts = entry.split('\t').next().unwrap_or_default();
            let size = facts.split_whitespace().nth(3);
            holds.bytes += size.and_then(|size| size.parse::<u64>().ok()).unwrap_or(0);
        }
        Ok(holds)
    }

    async fn project(&self, folder: &Path) -> Result<Project, AwayError> {
        if !folder.is_dir() {
            return Err(AwayError::NoProject);
        }
        let root = self
            .run(folder, None, words(["rev-parse", "--show-toplevel"]))
            .await
            .map_err(|_| AwayError::NotGit)?;
        let within = self
            .run(folder, None, words(["rev-parse", "--show-prefix"]))
            .await?;
        self.run(folder, None, words(["rev-parse", "--verify", "HEAD"]))
            .await
            .map_err(|_| AwayError::NoCommit)?;
        Ok(Project {
            root: PathBuf::from(root),
            within: PathBuf::from(within.trim_end_matches('/')),
        })
    }

    async fn is_free(
        &self,
        project: &Path,
        folder: &Path,
        branch: &str,
    ) -> Result<bool, AwayError> {
        Ok(!folder.exists() && !self.has_branch(project, branch).await?)
    }

    async fn make(&self, project: &Path, folder: &Path, branch: &str) -> Result<(), AwayError> {
        let tree = self.as_it_is(project).await?;
        self.add(project, folder, branch, "HEAD", None, false)
            .await?;
        self.fill(folder, &tree).await?;
        for path in self.secrets_missing(project, folder).await? {
            put_beside(project, folder, &path)?;
        }
        Ok(())
    }

    async fn has_branch(&self, project: &Path, branch: &str) -> Result<bool, AwayError> {
        let named = format!("refs/heads/{branch}");
        let known = ["show-ref", "--verify", "--quiet", &named];
        Ok(self.answers(project, &known).await?.is_some())
    }

    async fn branch_there(&self, project: &Path) -> Result<Option<String>, AwayError> {
        let named = self
            .answers(project, &["symbolic-ref", "--quiet", "HEAD"])
            .await?;
        Ok(named.and_then(|name| name.strip_prefix("refs/heads/").map(str::to_owned)))
    }

    async fn has_folder(
        &self,
        project: &Path,
        branch: &str,
        within: &Path,
    ) -> Result<bool, AwayError> {
        let mut listed = words(["--literal-pathspecs", "ls-tree", "-d", "--full-tree"]);
        listed.push(format!("refs/heads/{branch}").into());
        listed.push("--".into());
        listed.push(within.as_os_str().to_owned());
        let is_root = within.as_os_str().is_empty();
        Ok(is_root || !self.run(project, None, listed).await?.is_empty())
    }

    async fn make_from(
        &self,
        project: &Path,
        folder: &Path,
        branch: &str,
        from: &str,
        how: Filling,
    ) -> Result<(), AwayError> {
        let until = how.longest.map(|longest| clock::now() + longest);
        self.add(project, folder, branch, from, until, how.shares)
            .await?;
        for path in in_time(until, self.secrets_missing(project, folder)).await? {
            let is_env = path.rsplit('/').next().is_some_and(is_env);
            let put = match is_env {
                true => put_env_beside(project, folder, &path),
                false => put_beside(project, folder, &path).map(|_| ()),
            };
            if let Err(error) = put {
                tracing::warn!(%error, path, "a file git ignores is not in the new copy");
            }
        }
        Ok(())
    }

    async fn is_there(&self, folder: &Path) -> Result<bool, AwayError> {
        is_folder(folder)
    }

    async fn home(&self, project: &Path, folder: &Path) -> PathBuf {
        for place in [folder, project] {
            let shared = ["rev-parse", "--path-format=absolute", "--git-common-dir"];
            if place.is_dir() {
                if let Ok(home) = self.run(place, None, words(shared)).await {
                    return home.into();
                }
            }
        }
        project.to_owned()
    }

    async fn undo(&self, project: &Path, folder: &Path, branch: &str) -> Result<(), AwayError> {
        let home = self.home(project, folder).await;
        self.clears(&home, folder).await?;
        if !is_folder(&home)? || !self.has_branch(&home, branch).await? {
            return Ok(());
        }
        let gone = words(["branch", "--quiet", "-D", branch]);
        self.run(&home, None, gone).await.map(|_| ())
    }

    async fn remove_when_saved(&self, project: &Path, folder: &Path) -> Result<Cleared, AwayError> {
        if !is_folder(folder)? {
            return Ok(Cleared::Gone);
        }
        if let Some(work) = self.not_readable_whole(folder).await? {
            return Ok(Cleared::Stays(work));
        }
        let listed = self.listed(folder).await?;
        let open = self
            .run(
                folder,
                None,
                words(["status", "--porcelain", "--ignore-submodules=none"]),
            )
            .await?;
        let named = words([
            "for-each-ref",
            "--count=1",
            "--contains=HEAD",
            "refs/heads",
            "refs/tags",
            "refs/remotes",
        ]);
        if listed.hides_changes || !open.is_empty() {
            return Ok(Cleared::Stays(HeldWork::NoCommit));
        }
        if self.run(folder, None, named).await?.is_empty() {
            return Ok(Cleared::Stays(HeldWork::NoBranch));
        }
        let home = self.home(project, folder).await;
        self.run(&home, None, worktree("remove", &[folder.as_os_str()]))
            .await
            .map(|_| Cleared::Gone)
    }

    async fn drop_branch_when_saved(
        &self,
        home: &Path,
        folder: &Path,
        branch: &str,
    ) -> Result<DroppedBranch, AwayError> {
        let _alone = self.dropping.lock().await;
        if !is_folder(home)? {
            return Ok(DroppedBranch::NoRepository);
        }
        if !self.has_branch(home, branch).await? {
            return Ok(DroppedBranch::Gone);
        }
        let own = format!("refs/heads/{branch}");
        let listed = words(["worktree", "list", "--porcelain"]);
        let is_out = format!("branch {own}");
        let is_out = |listed: String| listed.lines().any(|line| line == is_out);
        if is_out(self.run(home, None, listed.clone()).await?) {
            let left = worktree("remove", &[folder.as_os_str()]);
            let is_left = unless_absent(folder.symlink_metadata())?.is_some();
            if is_left || self.run(home, None, left).await.is_err() {
                return Ok(DroppedBranch::Stays);
            }
            if is_out(self.run(home, None, listed).await?) {
                return Ok(DroppedBranch::Stays);
            }
        }
        let points_elsewhere = ["symbolic-ref", "--quiet", &own];
        if self.answers(home, &points_elsewhere).await?.is_some() {
            return Ok(DroppedBranch::Stays);
        }
        let tip = words(["rev-parse", "--verify", &own]);
        let tip = self.run(home, None, tip).await?;
        let contains = format!("--contains={tip}");
        let named = words([
            "for-each-ref",
            "--format=%(symref) %(refname)",
            &contains,
            "refs/heads",
            "refs/tags",
            "refs/remotes",
        ]);
        let others = self.run(home, None, named).await?;
        let mut others = others.lines().filter_map(|line| line.strip_prefix(' '));
        if !others.any(|name| name != own) {
            return Ok(DroppedBranch::Stays);
        }
        let gone = words(["update-ref", "--no-deref", "-d", &own, &tip]);
        self.run(home, None, gone)
            .await
            .map(|_| DroppedBranch::Gone)
    }
}
