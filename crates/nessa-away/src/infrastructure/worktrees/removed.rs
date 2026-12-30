use super::{
    git_failed, is_folder, put_beside, same_files::are_same, sizes::bytes_that_go_with,
    unless_absent, words, worktree, GitWorktrees,
};
use crate::{
    application::{CarriesWork, HeldWork, KeepsRemoved, Worktrees},
    domain::{AwayError, SavedWork},
};
use async_trait::async_trait;
use std::{ffi::OsStr, path::Path};

fn saved_as(name: &str) -> String {
    format!("refs/nessa/removed/{name}")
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

    async fn files_of(&self, folder: &Path) -> Result<Vec<u8>, AwayError> {
        let lists = [
            "ls-files",
            "-z",
            "--cached",
            "--others",
            "--exclude-standard",
        ];
        self.told(None, folder, &words(lists), &[]).await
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
        let scratch = tempfile::tempdir().map_err(git_failed)?;
        let index = self.index_in(folder, scratch.path()).await?;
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
        Ok(SavedWork { head, commit })
    }

    async fn comes_back(
        &self,
        project: &Path,
        folder: &Path,
        saved: &SavedWork,
        tried: &Path,
    ) -> Result<bool, AwayError> {
        self.builds(project, tried, saved).await?;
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

    async fn move_folder(&self, project: &Path, from: &Path, to: &Path) -> Result<(), AwayError> {
        if self.is_taken(to).await? {
            return Err(AwayError::Files(format!("{} is taken", to.display())));
        }
        if let Some(parent) = to.parent() {
            nessa_local_storage::create_directory(parent).map_err(git_failed)?;
        }
        std::fs::rename(from, to).map_err(|error| AwayError::Files(error.to_string()))?;
        let home = self.home(project, to).await;
        let knows = self.run(&home, None, worktree("repair", &[to.as_os_str()]));
        knows.await.map(|_| ())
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
        branch: &str,
        saved: &SavedWork,
    ) -> Result<(), AwayError> {
        self.builds(project, folder, saved).await?;
        let is_there = self.tip(project, branch).await?.as_deref() == Some(saved.head.as_str());
        if is_there && !self.is_out_elsewhere(folder, branch).await? {
            let named = format!("refs/heads/{branch}");
            self.run(folder, None, words(["symbolic-ref", "HEAD", &named]))
                .await?;
        }
        for path in self.secrets_missing(project, folder).await? {
            if let Err(error) = put_beside(project, folder, &path) {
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
            std::fs::remove_dir_all(folder).map_err(|error| AwayError::Files(error.to_string()))?;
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
