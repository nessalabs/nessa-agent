use super::{NotStarted, OwnCopies};
use crate::{application::Project, domain::AwayError};
use nessa_timer::clock;
use std::{future::Future, path::PathBuf, time::Duration};

pub const MOST_FILES_BY_ITSELF: usize = 50_000;
pub const MOST_BYTES_BY_ITSELF: u64 = 1 << 30;
pub const LONGEST_BY_ITSELF: Duration = Duration::from_secs(30);

async fn in_time<T>(
    until: clock::Instant,
    looks: impl Future<Output = Result<T, AwayError>>,
) -> Result<T, AwayError> {
    let looked = clock::timeout_at(until, looks).await;
    looked.unwrap_or_else(|_| Err(AwayError::Git("looking took too long".into())))
}

impl OwnCopies {
    pub(super) async fn starts_by_itself(
        &self,
        chat: String,
        folder: Option<PathBuf>,
        who: String,
    ) -> Result<(), NotStarted> {
        let until = clock::now() + self.longest_by_itself;
        let looked = match folder.as_deref() {
            Some(folder) => in_time(until, self.worktrees.project(folder)).await,
            None => Err(AwayError::NoProject),
        };
        if let Some(mut kept) = self.records.read(&chat)? {
            if let (true, Ok(project)) = (kept.is_made, &looked) {
                let place = kept.folder.join(&project.within);
                if kept.project == project.root && self.worktrees.is_there(&place).await? {
                    kept.within.clone_from(&project.within);
                    return Ok(self.records.save(&kept)?);
                }
            }
            self.make_way(&kept, "it is asked for again", &who).await?;
        }
        let fits = match looked {
            Ok(project) => in_time(until, self.leaves_nothing_out(project)).await,
            Err(error) => Err(error),
        };
        let (project, branch) = match fits {
            Ok(Some(fits)) => fits,
            Ok(None) => return Ok(()),
            Err(AwayError::NoProject | AwayError::NotGit | AwayError::NoCommit) => return Ok(()),
            Err(error) => {
                tracing::warn!(%error, chat, "a chat works in the project's folder: Nessa can't tell what is open there");
                return Ok(());
            }
        };
        match self
            .make(
                self.copy_for(chat.clone(), project, branch, who),
                Some(self.longest_by_itself),
            )
            .await
        {
            Err(NotStarted::Failed(error)) => {
                tracing::warn!(%error, chat, "a chat works in the project's folder: its own copy can't be made");
                Ok(())
            }
            made => made,
        }
    }

    async fn leaves_nothing_out(
        &self,
        project: Project,
    ) -> Result<Option<(Project, String)>, AwayError> {
        let (trees, root) = (&self.worktrees, &project.root);
        let Some(branch) = trees.branch_there(root).await? else {
            return Ok(None);
        };
        let tip = trees.tip(root, &branch).await?;
        if !trees.has_folder(root, &branch, &project.within).await? {
            return Ok(None);
        }
        let holds = trees.holds(root, &branch).await?;
        if holds.has_submodules
            || holds.files > MOST_FILES_BY_ITSELF
            || holds.bytes > MOST_BYTES_BY_ITSELF
        {
            return Ok(None);
        }
        let is_left_out =
            trees.is_not_whole(root).await?.is_some() || trees.has_open_changes(root).await?;
        let is_still_there = trees.branch_there(root).await?.as_ref() == Some(&branch)
            && trees.tip(root, &branch).await? == tip;
        Ok((!is_left_out && is_still_there).then_some((project, branch)))
    }
}
