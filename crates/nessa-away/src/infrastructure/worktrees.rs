#![allow(clippy::disallowed_types)]
use crate::{
    application::{Cleared, HeldWork, Project, Worktrees},
    domain::AwayError,
};
use async_trait::async_trait;
use std::{
    ffi::{OsStr, OsString},
    io::{ErrorKind, Seek, Write},
    path::{Path, PathBuf},
    process::Stdio,
};
use workspace_sdk::moving::ignored_secrets;

pub struct GitWorktrees {
    program: OsString,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Submodules {
    None,
    Empty,
    Filled,
}

impl Default for GitWorktrees {
    fn default() -> Self {
        Self {
            program: "git".into(),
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

fn words<const N: usize>(words: [&str; N]) -> Vec<OsString> {
    words.iter().map(OsString::from).collect()
}

const SEARCH_ENDS: &str = "GIT_CEILING_DIRECTORIES";

impl GitWorktrees {
    fn git(&self, at: &Path) -> tokio::process::Command {
        let mut command = tokio::process::Command::new(&self.program);
        for (name, _) in std::env::vars_os() {
            if name != SEARCH_ENDS && name.as_encoded_bytes().starts_with(b"GIT_") {
                command.env_remove(name);
            }
        }
        command
            .env("GIT_TERMINAL_PROMPT", "0")
            .env("LC_ALL", "C")
            .args([
                "-c",
                "core.hooksPath=/dev/null",
                "-c",
                "core.fsmonitor=false",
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
        let ran = command.args(args).output().await.map_err(git_failed)?;
        if !ran.status.success() {
            return Err(refused(&ran.stderr));
        }
        Ok(String::from_utf8_lossy(&ran.stdout).trim_end().to_owned())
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

    async fn submodules(&self, folder: &Path) -> Result<Submodules, AwayError> {
        let kept = self
            .run(folder, None, words(["rev-parse", "--git-path", "modules"]))
            .await?;
        let has_files =
            |place: &Path| std::fs::read_dir(place).map(|mut entries| entries.next().is_some());
        match has_files(&folder.join(kept)) {
            Ok(false) => {}
            Ok(true) => return Ok(Submodules::Filled),
            Err(error) if error.kind() == ErrorKind::NotFound => {}
            Err(error) => return Err(git_failed(error)),
        }
        let listed = self
            .run(folder, None, words(["ls-files", "--stage", "-z"]))
            .await?;
        let mut found = Submodules::None;
        for entry in listed.split('\0') {
            let Some((facts, path)) = entry.split_once('\t') else {
                continue;
            };
            if !facts.starts_with("160000 ") {
                continue;
            }
            if has_files(&folder.join(path)).unwrap_or(true) {
                return Ok(Submodules::Filled);
            }
            found = Submodules::Empty;
        }
        Ok(found)
    }

    async fn has_worktree_inside(&self, folder: &Path) -> Result<bool, AwayError> {
        let folder = folder.canonicalize().map_err(git_failed)?;
        let listed = words(["worktree", "list", "--porcelain"]);
        let listed = self.run(&folder, None, listed).await?;
        let mut others = listed
            .lines()
            .filter_map(|line| line.strip_prefix("worktree "))
            .filter_map(|path| Path::new(path).canonicalize().ok());
        Ok(others.any(|other| other != folder && other.starts_with(&folder)))
    }

    async fn as_it_is(&self, project: &Path) -> Result<String, AwayError> {
        let own = self
            .run(project, None, words(["rev-parse", "--git-path", "index"]))
            .await?;
        let scratch = tempfile::tempdir().map_err(git_failed)?;
        let index = scratch.path().join("index");
        match std::fs::copy(project.join(own), &index) {
            Ok(_) => {}
            Err(error) if error.kind() == ErrorKind::NotFound => {
                self.run(project, Some(&index), words(["read-tree", "HEAD"]))
                    .await?;
            }
            Err(error) => return Err(git_failed(error)),
        }
        self.run(project, Some(&index), words(["add", "--all", "--", ":/"]))
            .await?;
        self.run(project, Some(&index), words(["write-tree"])).await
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
    ) -> Result<(), AwayError> {
        if let Some(parent) = folder.parent() {
            nessa_local_storage::create_directory(parent).map_err(git_failed)?;
        }
        let new = [
            OsStr::new("--quiet"),
            OsStr::new("--no-track"),
            OsStr::new("-b"),
            OsStr::new(branch),
            folder.as_os_str(),
            OsStr::new(from),
        ];
        self.run(project, None, worktree("add", &new))
            .await
            .map(drop)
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

fn put_beside(project: &Path, folder: &Path, path: &str) -> Result<(), AwayError> {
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
    match std::fs::copy(project.join(path), target) {
        Err(error) if error.kind() != ErrorKind::NotFound => Err(failed(error)),
        _ => Ok(()),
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
        self.add(project, folder, branch, "HEAD").await?;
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
    ) -> Result<(), AwayError> {
        self.add(project, folder, branch, &format!("refs/heads/{from}"))
            .await?;
        for path in self.secrets_missing(project, folder).await? {
            if let Err(error) = put_beside(project, folder, &path) {
                tracing::warn!(%error, path, "a file git ignores is not in the new copy");
            }
        }
        Ok(())
    }

    async fn is_there(&self, folder: &Path) -> bool {
        folder.is_dir()
    }

    async fn undo(&self, project: &Path, folder: &Path, branch: &str) -> Result<(), AwayError> {
        let home = self.home(project, folder).await;
        let force = OsStr::new("--force");
        let gone = [force, force, folder.as_os_str()];
        if let Err(error) = self.run(&home, None, worktree("remove", &gone)).await {
            tracing::warn!(%error, "git doesn't know the folder of a half made place");
        }
        if folder.exists() {
            std::fs::remove_dir_all(folder).map_err(git_failed)?;
        }
        if !home.is_dir() || !self.has_branch(&home, branch).await? {
            return Ok(());
        }
        let gone = words(["branch", "--quiet", "-D", branch]);
        self.run(&home, None, gone).await.map(|_| ())
    }

    async fn remove_when_saved(&self, project: &Path, folder: &Path) -> Result<Cleared, AwayError> {
        if !folder.is_dir() {
            return Ok(Cleared::Gone);
        }
        let submodules = self.submodules(folder).await?;
        if submodules == Submodules::Filled || self.has_worktree_inside(folder).await? {
            return Ok(Cleared::Stays(HeldWork::OtherRepository));
        }
        let open = self
            .run(
                folder,
                None,
                words([
                    "status",
                    "--porcelain",
                    "--untracked-files=all",
                    "--ignore-submodules=none",
                ]),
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
        if !open.is_empty() {
            return Ok(Cleared::Stays(HeldWork::NoCommit));
        }
        if self.run(folder, None, named).await?.is_empty() {
            return Ok(Cleared::Stays(HeldWork::NoBranch));
        }
        let home = self.home(project, folder).await;
        let mut gone = (submodules == Submodules::Empty)
            .then_some(OsStr::new("--force"))
            .into_iter()
            .collect::<Vec<_>>();
        gone.push(folder.as_os_str());
        self.run(&home, None, worktree("remove", &gone))
            .await
            .map(|_| Cleared::Gone)
    }

    async fn drop_branch_when_saved(
        &self,
        project: &Path,
        branch: &str,
    ) -> Result<bool, AwayError> {
        let home = self.home(project, project).await;
        if !home.is_dir() || !self.has_branch(&home, branch).await? {
            return Ok(true);
        }
        let own = format!("refs/heads/{branch}");
        let contains = format!("--contains={own}");
        let named = words([
            "for-each-ref",
            "--format=%(refname)",
            &contains,
            "refs/heads",
            "refs/tags",
            "refs/remotes",
        ]);
        let others = self.run(&home, None, named).await?;
        if !others.lines().any(|name| name != own) {
            return Ok(false);
        }
        let gone = words(["branch", "--quiet", "-D", branch]);
        self.run(&home, None, gone).await.map(|_| true)
    }
}
