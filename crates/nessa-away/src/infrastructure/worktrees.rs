#![allow(clippy::disallowed_types)]
use crate::{
    application::{Project, Worktrees},
    domain::AwayError,
};
use async_trait::async_trait;
use std::{
    ffi::{OsStr, OsString},
    io::ErrorKind,
    path::{Path, PathBuf},
    process::Stdio,
};
use workspace_sdk::moving::ignored_secrets;

pub struct GitWorktrees {
    program: OsString,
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

fn words<const N: usize>(words: [&str; N]) -> Vec<OsString> {
    words.iter().map(OsString::from).collect()
}

const SEARCH_ENDS: &str = "GIT_CEILING_DIRECTORIES";

impl GitWorktrees {
    async fn run(
        &self,
        at: &Path,
        index: Option<&Path>,
        args: Vec<OsString>,
    ) -> Result<String, AwayError> {
        let mut command = tokio::process::Command::new(&self.program);
        for (name, _) in std::env::vars_os() {
            if name != SEARCH_ENDS && name.as_encoded_bytes().starts_with(b"GIT_") {
                command.env_remove(name);
            }
        }
        if let Some(index) = index {
            command.env("GIT_INDEX_FILE", index);
        }
        let ran = command
            .env("GIT_TERMINAL_PROMPT", "0")
            .env("LC_ALL", "C")
            .args([
                "-c",
                "core.hooksPath=/dev/null",
                "-c",
                "core.fsmonitor=false",
            ])
            .args(args)
            .current_dir(at)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .output()
            .await
            .map_err(git_failed)?;
        if !ran.status.success() {
            let said = String::from_utf8_lossy(&ran.stderr);
            return Err(AwayError::Git(
                said.lines()
                    .rfind(|line| !line.trim().is_empty())
                    .unwrap_or("it failed")
                    .to_owned(),
            ));
        }
        Ok(String::from_utf8_lossy(&ran.stdout).trim_end().to_owned())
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

    async fn has_branch(&self, project: &Path, branch: &str) -> Result<bool, AwayError> {
        let known = self
            .run(project, None, words(["branch", "--list", branch]))
            .await?;
        Ok(!known.is_empty())
    }

    async fn fill(&self, folder: &Path, tree: &str) -> Result<(), AwayError> {
        self.run(folder, None, words(["read-tree", "--reset", "-u", tree]))
            .await?;
        self.run(folder, None, words(["reset", "--quiet", "--mixed", "HEAD"]))
            .await
            .map(|_| ())
    }
}

fn copy_ignored_secrets(project: &Path, folder: &Path) -> Result<(), AwayError> {
    for path in ignored_secrets(project).map_err(git_failed)? {
        let target = folder.join(&path);
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent).map_err(git_failed)?;
        }
        match std::fs::copy(project.join(&path), target) {
            Err(error) if error.kind() != ErrorKind::NotFound => return Err(git_failed(error)),
            _ => {}
        }
    }
    Ok(())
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
        if let Some(parent) = folder.parent() {
            nessa_local_storage::create_directory(parent).map_err(git_failed)?;
        }
        let new = [
            OsStr::new("--quiet"),
            OsStr::new("-b"),
            OsStr::new(branch),
            folder.as_os_str(),
            OsStr::new("HEAD"),
        ];
        self.run(project, None, worktree("add", &new)).await?;
        self.fill(folder, &tree).await?;
        let (project, folder) = (project.to_owned(), folder.to_owned());
        tokio::task::spawn_blocking(move || copy_ignored_secrets(&project, &folder))
            .await
            .map_err(git_failed)?
    }

    async fn undo(&self, project: &Path, folder: &Path, branch: &str) -> Result<(), AwayError> {
        let force = OsStr::new("--force");
        let gone = [force, force, folder.as_os_str()];
        if let Err(error) = self.run(project, None, worktree("remove", &gone)).await {
            tracing::warn!(%error, "git doesn't know the folder of a half made place");
        }
        if folder.exists() {
            std::fs::remove_dir_all(folder).map_err(git_failed)?;
        }
        if !project.is_dir() || !self.has_branch(project, branch).await? {
            return Ok(());
        }
        let gone = words(["branch", "--quiet", "-D", branch]);
        if let Err(error) = self.run(project, None, gone).await {
            tracing::warn!(%error, branch, "the branch of a place that goes stays");
        }
        Ok(())
    }

    async fn remove_when_saved(&self, project: &Path, folder: &Path) -> Result<bool, AwayError> {
        if !folder.is_dir() {
            return Ok(true);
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
        if !open.is_empty() || self.run(folder, None, named).await?.is_empty() {
            return Ok(false);
        }
        let gone = [OsStr::new("--force"), folder.as_os_str()];
        self.run(project, None, worktree("remove", &gone))
            .await
            .map(|_| true)
    }
}
