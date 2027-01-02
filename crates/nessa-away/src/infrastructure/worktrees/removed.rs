use super::{
    git_failed,
    ignored_files::without,
    is_folder, put_secret,
    same_files::are_same,
    sizes::{bytes_that_go_with, has_one_of, last_change_ms},
    unless_absent, words, worktree, GitWorktrees,
};
use crate::{
    application::{CarriesWork, HeldWork, KeepsRemoved, Worktrees},
    domain::{AwayError, SavedWork},
};
use async_trait::async_trait;
use std::{
    ffi::OsStr,
    os::unix::{ffi::OsStrExt, fs::PermissionsExt},
    path::{Path, PathBuf},
};

fn saved_as(name: &str) -> String {
    format!("refs/nessa/removed/{name}")
}

fn is_known_at(folder: &Path) -> bool {
    let link = folder.join(".git");
    let named = |file: &Path| std::fs::read_to_string(file).ok();
    let Some(state) = named(&link).and_then(|it| {
        let place = it.trim_end().strip_prefix("gitdir: ")?;
        Some(folder.join(place))
    }) else {
        return false;
    };
    let known = named(&state.join("gitdir")).map(|it| state.join(it.trim_end()));
    let (known, link) = (known.map(|it| it.canonicalize()), link.canonicalize());
    matches!((known, link), (Some(Ok(known)), Ok(link)) if known == link)
}

fn remove_all(folder: &Path) -> std::io::Result<()> {
    let mut waiting = vec![folder.to_owned()];
    while let Some(place) = waiting.pop() {
        let facts = place.symlink_metadata()?;
        let mut may = facts.permissions();
        if may.mode() & 0o700 != 0o700 {
            may.set_mode(may.mode() | 0o700);
            std::fs::set_permissions(&place, may)?;
        }
        for entry in std::fs::read_dir(&place)? {
            let entry = entry?;
            if entry.file_type()?.is_dir() {
                waiting.push(entry.path());
            }
        }
    }
    std::fs::remove_dir_all(folder)
}

const LEFT: &str = "left-";

fn clears(folder: &Path) -> std::io::Result<()> {
    let Some(place) = folder.parent() else {
        return remove_all(folder);
    };
    for entry in std::fs::read_dir(place)?.flatten() {
        if entry.file_name().as_bytes().starts_with(LEFT.as_bytes()) {
            let _ = remove_all(&entry.path());
        }
    }
    let Err(error) = remove_all(folder) else {
        return Ok(());
    };
    let left = tempfile::Builder::new().prefix(LEFT).tempdir_in(place)?;
    std::fs::rename(folder, left.path().join("folder"))?;
    let left = left.keep();
    tracing::warn!(%error, left = %left.display(), "a cleared folder could not be deleted");
    Ok(())
}

impl GitWorktrees {
    async fn head(&self, folder: &Path) -> Result<String, AwayError> {
        let head = words(["rev-parse", "--verify", "HEAD^{commit}"]);
        self.run(folder, None, head).await
    }

    async fn builds(
        &self,
        project: &Path,
        folder: &Path,
        saved: &SavedWork,
    ) -> Result<(), AwayError> {
        if let Some(parent) = folder.parent() {
            nessa_local_storage::create_directory(parent).map_err(git_failed)?;
        }
        let new = [
            OsStr::new("--force"),
            OsStr::new("--quiet"),
            OsStr::new("--no-checkout"),
            OsStr::new("--detach"),
            folder.as_os_str(),
            OsStr::new(&saved.head),
        ];
        self.run(project, None, worktree("add", &new)).await?;
        let files = format!("{}^{{tree}}", saved.commit);
        let fills = words(["read-tree", "--reset", "-u", &files]);
        self.run(folder, None, fills).await?;
        let staged = format!("{}^2^{{tree}}", saved.commit);
        self.run(folder, None, words(["read-tree", &staged]))
            .await?;
        let refresh = ["update-index", "-q", "--refresh"];
        let looked = self.git(folder).args(refresh).output().await;
        looked.map_err(git_failed).map(|_| ())
    }

    async fn staged_in(&self, folder: &Path) -> Result<Vec<u8>, AwayError> {
        let mut lists = words(["ls-files", "-z", "--stage", "--", ":/"]);
        lists.extend(without(&self.what_does_not_count(folder).await?));
        self.told(None, folder, &lists, &[]).await
    }

    async fn files_of(&self, folder: &Path) -> Result<Vec<u8>, AwayError> {
        let lists = [
            "ls-files",
            "-z",
            "--cached",
            "--others",
            "--exclude-standard",
            "--",
        ];
        let mut lists = words(lists);
        lists.push(":/".into());
        lists.extend(without(&self.what_does_not_count(folder).await?));
        self.told(None, folder, &lists, &[]).await
    }
}

#[async_trait]
impl KeepsRemoved for GitWorktrees {
    async fn frees(&self, folder: &Path) -> Result<u64, AwayError> {
        let folder = folder.to_owned();
        tokio::task::spawn_blocking(move || bytes_that_go_with(&folder))
            .await
            .map_err(git_failed)?
            .map_err(|error| AwayError::Files(error.to_string()))
    }

    async fn has_one_of(&self, folder: &Path, others: Vec<PathBuf>) -> Result<bool, AwayError> {
        let folder = folder.to_owned();
        tokio::task::spawn_blocking(move || has_one_of(&folder, &others))
            .await
            .map_err(|error| AwayError::Files(error.to_string()))
    }

    async fn last_change_ms(&self, folder: &Path) -> Result<u64, AwayError> {
        let folder = folder.to_owned();
        tokio::task::spawn_blocking(move || last_change_ms(&folder))
            .await
            .map_err(git_failed)?
            .map_err(|error| AwayError::Files(error.to_string()))
    }

    async fn cannot_be_saved(&self, folder: &Path) -> Result<Option<HeldWork>, AwayError> {
        if let Some(work) = self.not_readable_whole(folder).await? {
            return Ok(Some(work));
        }
        if let Some(work) = self.is_not_whole(folder).await? {
            return Ok(Some(work));
        }
        Ok(None)
    }

    async fn save_whole(
        &self,
        project: &Path,
        folder: &Path,
        name: &str,
    ) -> Result<SavedWork, AwayError> {
        let head = self.head(folder).await?;
        let branch = self.branch_there(folder).await?;
        let scratch = tempfile::tempdir().map_err(git_failed)?;
        let index = self.index_in(folder, scratch.path()).await?;
        self.unstages(folder, Some(&index)).await?;
        let staged = self
            .run(folder, Some(&index), words(["write-tree"]))
            .await?;
        let files = self.everything(folder, &index).await?;
        let why = "Nessa kept this before it removed the folder";
        let staged = self.commit(folder, &staged, &[&head], why).await?;
        let commit = self.commit(folder, &files, &[&head, &staged], why).await?;
        let named = saved_as(name);
        self.run(project, None, words(["update-ref", &named, &commit]))
            .await?;
        Ok(SavedWork {
            head,
            branch,
            commit,
        })
    }

    async fn comes_back(
        &self,
        project: &Path,
        folder: &Path,
        saved: &SavedWork,
        tried: &Path,
    ) -> Result<bool, AwayError> {
        self.builds(project, tried, saved).await?;
        if self.staged_in(folder).await? != self.staged_in(tried).await? {
            return Ok(false);
        }
        let (there, back) = (self.files_of(folder).await?, self.files_of(tried).await?);
        let (folder, tried) = (folder.to_owned(), tried.to_owned());
        tokio::task::spawn_blocking(move || are_same(&folder, &there, &tried, &back))
            .await
            .map_err(git_failed)?
            .map_err(|error| AwayError::Files(error.to_string()))
    }

    async fn is_taken(&self, folder: &Path) -> Result<bool, AwayError> {
        Ok(unless_absent(folder.symlink_metadata())?.is_some())
    }

    async fn move_folder(&self, from: &Path, to: &Path) -> Result<(), AwayError> {
        if self.is_taken(to).await? {
            return Err(AwayError::Files(format!("{} is taken", to.display())));
        }
        if let Some(parent) = to.parent() {
            nessa_local_storage::create_directory(parent).map_err(git_failed)?;
        }
        std::fs::rename(from, to).map_err(|error| AwayError::Files(error.to_string()))
    }

    async fn takes_up(&self, project: &Path, folder: &Path) -> Result<(), AwayError> {
        let elsewhere = || AwayError::Git(format!("git has {} elsewhere", folder.display()));
        if !folder.join(".git").is_file() {
            return Err(elsewhere());
        }
        if is_known_at(folder) {
            return Ok(());
        }
        let home = self.home(project, folder).await;
        let knows = worktree("repair", &[folder.as_os_str()]);
        if let Err(error) = self.run(&home, None, knows).await {
            tracing::debug!(%error, "git could not repair every worktree of the project");
        }
        is_known_at(folder).then_some(()).ok_or_else(elsewhere)
    }

    async fn has_saved(&self, project: &Path, saved: &SavedWork) -> Result<bool, AwayError> {
        let whole = format!("{}^{{commit}}", saved.commit);
        let known = self.git(project).args(["cat-file", "-e", &whole]).output();
        Ok(known.await.map_err(git_failed)?.status.success())
    }

    async fn make_saved(
        &self,
        project: &Path,
        folder: &Path,
        lands: &Path,
        saved: &SavedWork,
    ) -> Result<(), AwayError> {
        self.builds(project, folder, saved).await?;
        if let Some(branch) = &saved.branch {
            let tip = self.tip(project, branch).await?;
            let is_same = tip.as_ref() == Some(&saved.head);
            if is_same && !self.is_out_elsewhere(folder, branch).await? {
                let named = format!("refs/heads/{branch}");
                self.run(folder, None, words(["symbolic-ref", "HEAD", &named]))
                    .await?;
            }
        }
        let secrets = self.secrets_missing(project, folder).await?;
        for path in &secrets {
            if let Err(error) = put_secret(project, folder, lands, (path, &secrets)) {
                tracing::warn!(%error, path, "a file git ignores did not come back");
            }
        }
        Ok(())
    }

    async fn drop_saved(&self, project: &Path, name: &str) -> Result<(), AwayError> {
        let named = saved_as(name);
        self.run(project, None, words(["update-ref", "-d", &named]))
            .await
            .map(|_| ())
    }

    async fn clear(&self, project: &Path, folder: &Path) -> Result<(), AwayError> {
        let home = self.home(project, folder).await;
        if self.is_taken(folder).await? {
            let folder = folder.to_owned();
            tokio::task::spawn_blocking(move || clears(&folder))
                .await
                .map_err(git_failed)?
                .map_err(|error| AwayError::Files(error.to_string()))?;
        }
        if is_folder(&home)? {
            let force = OsStr::new("--force");
            let gone = worktree("remove", &[force, force, folder.as_os_str()]);
            if let Err(error) = self.run(&home, None, gone).await {
                tracing::debug!(%error, "git did not know the folder that was cleared");
            }
        }
        Ok(())
    }
}
