use super::{readable, OwnCopies};
use crate::{
    application::{aways::now_ms, HeldWork},
    domain::{AwayError, OwnCopy, RemovedCopy},
};
use std::path::Path;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CopyStands {
    Used,
    Kept,
    Removed { at_ms: u64 },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CopyListed {
    pub copy: OwnCopy,
    pub stands: CopyStands,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CopyLook {
    pub frees_bytes: u64,
    pub held_by: Option<HeldWork>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NotCleared {
    NotKept,
    Held(HeldWork),
    Changed,
    Failed(AwayError),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NotBroughtBack {
    NotRemoved,
    NoProject,
    Failed(AwayError),
}

impl From<AwayError> for NotCleared {
    fn from(error: AwayError) -> Self {
        Self::Failed(error)
    }
}

impl From<AwayError> for NotBroughtBack {
    fn from(error: AwayError) -> Self {
        Self::Failed(error)
    }
}

impl OwnCopies {
    pub fn list(&self) -> Result<Vec<CopyListed>, AwayError> {
        let listed = |stands: CopyStands| {
            move |copy: OwnCopy| CopyListed {
                copy,
                stands: stands.clone(),
            }
        };
        let used = readable(Ok(self.records.all()?));
        let kept = readable(Ok(self.records.all_kept()?));
        let (removed, unreadable) = self.records.all_removed()?;
        for file in &unreadable {
            tracing::error!(file, "the record of a removed copy can't be read");
        }
        let is_kept = |chat: &str| kept.iter().any(|copy| copy.chat == chat);
        let removed: Vec<_> = removed
            .into_iter()
            .filter(|removed| !is_kept(&removed.copy.chat))
            .map(|removed| CopyListed {
                stands: CopyStands::Removed {
                    at_ms: removed.at_ms,
                },
                copy: removed.copy,
            })
            .collect();
        let used = used.into_iter().filter(|copy| copy.is_made);
        let used: Vec<_> = used.filter(|copy| !is_kept(&copy.chat)).collect();
        let mut all: Vec<_> = used.into_iter().map(listed(CopyStands::Used)).collect();
        all.extend(kept.into_iter().map(listed(CopyStands::Kept)));
        all.extend(removed);
        all.sort_by(|one, other| {
            (&one.copy.project, &one.copy.chat).cmp(&(&other.copy.project, &other.copy.chat))
        });
        Ok(all)
    }

    pub async fn look_into(&self, chat: &str) -> Result<Option<CopyLook>, AwayError> {
        let kept = self.records.read_kept(chat)?;
        let is_kept = kept.is_some();
        let Some(copy) = kept.or(self.of(chat)?) else {
            return Ok(None);
        };
        if !self.worktrees.is_there(&copy.folder).await? {
            return Ok(None);
        }
        let held_by = if is_kept {
            self.worktrees.cannot_be_saved(&copy.folder).await?
        } else {
            None
        };
        Ok(Some(CopyLook {
            frees_bytes: self.worktrees.frees(&copy.folder).await?,
            held_by,
        }))
    }

    pub async fn clear_kept(&self, chat: &str, who: &str) -> Result<(), NotCleared> {
        let lock = self.locks.of(chat);
        let _held = lock.lock().await;
        self.settle_removed(chat).await?;
        let Some(copy) = self.records.read_kept(chat)? else {
            return Err(NotCleared::NotKept);
        };
        let trees = &self.worktrees;
        if !trees.is_there(&copy.folder).await? {
            self.end_if_gone(&copy).await?;
            return Err(NotCleared::NotKept);
        }
        if let Some(work) = trees.cannot_be_saved(&copy.folder).await? {
            return Err(NotCleared::Held(work));
        }
        let saved = trees
            .save_whole(&copy.project, &copy.folder, &copy.chat)
            .await?;
        let mut removed = RemovedCopy {
            copy,
            saved,
            at_ms: now_ms(),
            is_clear: false,
        };
        self.records.save_removed(&removed)?;
        let copy = &removed.copy;
        let is_the_same = trees.is_still(&copy.folder, &removed.saved).await;
        if is_the_same != Ok(true) {
            self.records.remove_removed(chat)?;
            trees.drop_saved(&copy.project, chat).await?;
            return Err(match is_the_same {
                Ok(_) => NotCleared::Changed,
                Err(error) => NotCleared::Failed(error),
            });
        }
        self.note_removal(&removed, "copy_removed", false, who)?;
        self.records.remove_kept(chat)?;
        self.finish_clearing(&mut removed).await?;
        Ok(())
    }

    pub async fn bring_back(&self, chat: &str, who: &str) -> Result<(), NotBroughtBack> {
        let lock = self.locks.of(chat);
        let _held = lock.lock().await;
        self.settle_removed(chat).await?;
        let Some(mut removed) = self.records.read_removed(chat)? else {
            return Err(NotBroughtBack::NotRemoved);
        };
        if self.records.read(chat)?.is_some() {
            return Err(AwayError::AtWork.into());
        }
        let project = removed.copy.project.clone();
        let trees = &self.worktrees;
        if !trees.is_there(&project).await? || !trees.has_saved(&project, &removed.saved).await? {
            return Err(NotBroughtBack::NoProject);
        }
        removed.is_clear = false;
        self.records.save_removed(&removed)?;
        let copy = &removed.copy;
        let made = trees
            .make_saved(&project, &copy.folder, &copy.branch, &removed.saved)
            .await
            .and_then(|()| self.note_removal(&removed, "copy_brought_back", true, who))
            .and_then(|()| self.records.keep(copy));
        if let Err(error) = made {
            if let Err(stays) = self.finish_clearing(&mut removed).await {
                tracing::warn!(%stays, chat, "a copy that did not come back is not cleared yet");
            }
            return Err(error.into());
        }
        if let Err(error) = self.forget_removed(chat, &project).await {
            tracing::warn!(%error, chat, "what was saved of a copy that came back goes later");
        }
        Ok(())
    }

    pub(super) async fn look_at_removed(&self, chat: &str) -> Result<(), AwayError> {
        let lock = self.locks.of(chat);
        let Ok(_held) = lock.try_lock() else {
            return Ok(());
        };
        self.settle_removed(chat).await
    }

    pub(super) async fn settle_removed(&self, chat: &str) -> Result<(), AwayError> {
        let Some(mut removed) = self.records.read_removed(chat)? else {
            return Ok(());
        };
        if self.records.read_kept(chat)?.is_some() {
            if !self.worktrees.is_there(&removed.copy.folder).await? {
                self.records.remove_kept(chat)?;
                return self.finish_clearing(&mut removed).await;
            }
            return self.forget_removed(chat, &removed.copy.project).await;
        }
        if removed.is_clear {
            return Ok(());
        }
        self.finish_clearing(&mut removed).await
    }

    async fn forget_removed(&self, chat: &str, project: &Path) -> Result<(), AwayError> {
        if self.worktrees.is_there(project).await? {
            self.worktrees.drop_saved(project, chat).await?;
        }
        self.records.remove_removed(chat)
    }

    async fn finish_clearing(&self, removed: &mut RemovedCopy) -> Result<(), AwayError> {
        let copy = &removed.copy;
        self.worktrees.clear(&copy.project, &copy.folder).await?;
        removed.is_clear = true;
        self.records.save_removed(removed)
    }

    fn note_removal(
        &self,
        removed: &RemovedCopy,
        action: &'static str,
        comes_back: bool,
        who: &str,
    ) -> Result<(), AwayError> {
        let copy = &removed.copy;
        let there = format!("{}; kept", super::standing(copy));
        let gone = format!(
            "{}; saved={}",
            super::branch_only(copy),
            removed.saved.commit
        );
        let moved = if comes_back {
            (gone.as_str(), there.as_str())
        } else {
            (there.as_str(), gone.as_str())
        };
        self.note(copy, action, moved, "asked", None, who)
    }
}
