use super::{git_failed, is_folder, put_beside, sizes::bytes_that_go_with, words, GitWorktrees};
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
        let tree = self.as_it_is(folder).await?;
        let why = "Nessa kept this before it removed the folder";
        let commit = self.commit(folder, &tree, &[&head], why).await?;
        let named = saved_as(name);
        self.run(project, None, words(["update-ref", &named, &commit]))
            .await?;
        Ok(SavedWork { head, commit })
    }

    async fn is_still(&self, folder: &Path, saved: &SavedWork) -> Result<bool, AwayError> {
        if self.cannot_be_saved(folder).await?.is_some() || self.head(folder).await? != saved.head {
            return Ok(false);
        }
        let tree = format!("{}^{{tree}}", saved.commit);
        let tree = words(["rev-parse", "--verify", &tree]);
        Ok(self.as_it_is(folder).await? == self.run(folder, None, tree).await?)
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
        let new = [
            OsStr::new("--quiet"),
            OsStr::new("--no-checkout"),
            OsStr::new("--detach"),
            folder.as_os_str(),
            OsStr::new(&saved.head),
        ];
        self.run(project, None, super::worktree("add", &new))
            .await?;
        self.fill(folder, &format!("{}^{{tree}}", saved.commit))
            .await?;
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
        if !is_folder(&home)? && !is_folder(folder)? {
            return Ok(());
        }
        self.clears(&home, folder).await
    }
}
