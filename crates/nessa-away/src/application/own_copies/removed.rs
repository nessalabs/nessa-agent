use super::{readable, OwnCopies, NESSA};
use crate::{
    application::{aways::now_ms, HeldWork},
    domain::{AwayError, OwnCopy, RemovedCopy},
};
use std::path::{Path, PathBuf};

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
    Failed(AwayError),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NotBroughtBack {
    NotRemoved,
    NoProject,
    FolderTaken,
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

fn gone(removed: &RemovedCopy) -> String {
    let branch = super::branch_only(&removed.copy);
    format!("{branch}; saved={}", removed.saved.commit)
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
        let mut removed: Vec<_> = removed
            .into_iter()
            .filter(|removed| !is_kept(&removed.copy.chat))
            .collect();
        removed.sort_by_key(|removed| std::cmp::Reverse(removed.at_ms));
        let removed = removed.into_iter().map(|removed| CopyListed {
            stands: CopyStands::Removed {
                at_ms: removed.at_ms,
            },
            copy: removed.copy,
        });
        let used = used.into_iter().filter(|copy| copy.is_made);
        let used: Vec<_> = used.filter(|copy| !is_kept(&copy.chat)).collect();
        let mut all: Vec<_> = used.into_iter().map(listed(CopyStands::Used)).collect();
        all.extend(kept.into_iter().map(listed(CopyStands::Kept)));
        all.sort_by(|one, other| {
            (&one.copy.project, &one.copy.chat).cmp(&(&other.copy.project, &other.copy.chat))
        });
        all.extend(removed);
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

    fn aside(&self, chat: &str) -> PathBuf {
        self.root.with_file_name("moving").join(chat)
    }

    fn tried(&self, chat: &str) -> PathBuf {
        self.root.with_file_name("trying").join(chat)
    }

    pub async fn clear_kept(&self, chat: &str, who: &str) -> Result<(), NotCleared> {
        let lock = self.locks.of(chat);
        let _held = lock.lock().await;
        self.settle_removed(chat).await?;
        let Some(copy) = self.records.read_kept(chat)? else {
            return Err(NotCleared::NotKept);
        };
        if !self.worktrees.is_there(&copy.folder).await? {
            self.end_if_gone(&copy).await?;
            return Err(NotCleared::NotKept);
        }
        let cleared = self.clears_away(&copy, who).await;
        if let Err(why) = &cleared {
            let why = match why {
                NotCleared::Held(work) => work.why().to_owned(),
                NotCleared::Failed(error) => error.to_string(),
                NotCleared::NotKept => return cleared,
            };
            let stays = format!("{}; kept", super::standing(&copy));
            let moved = (stays.as_str(), stays.as_str());
            self.note(&copy, "copy_removed", moved, "asked", Some(why), who)?;
        }
        cleared
    }

    async fn clears_away(&self, copy: &OwnCopy, who: &str) -> Result<(), NotCleared> {
        let (trees, chat) = (&self.worktrees, copy.chat.as_str());
        if let Some(work) = trees.cannot_be_saved(&copy.folder).await? {
            return Err(NotCleared::Held(work));
        }
        let aside = self.aside(chat);
        trees
            .move_folder(&copy.project, &copy.folder, &aside)
            .await?;
        let mut removed = match self.saves(copy, &aside).await {
            Ok(removed) => removed,
            Err(why) => {
                self.settle_removed(chat).await?;
                return Err(why);
            }
        };
        let let_go = self
            .records
            .save_removed(&removed)
            .and_then(|()| self.note_removal(&removed, "copy_removed", false, "asked", who))
            .and_then(|()| self.records.remove_kept(chat));
        if let Err(error) = let_go {
            self.settle_removed(chat).await?;
            return Err(error.into());
        }
        if let Err(error) = self.finish_clearing(&mut removed).await {
            tracing::warn!(%error, chat, "the folder of a removed copy is cleared later");
        }
        Ok(())
    }

    async fn saves(&self, copy: &OwnCopy, aside: &Path) -> Result<RemovedCopy, NotCleared> {
        let (trees, project) = (&self.worktrees, &copy.project);
        if let Some(work) = trees.cannot_be_saved(aside).await? {
            return Err(NotCleared::Held(work));
        }
        let tried = self.tried(&copy.chat);
        trees.clear(project, &tried).await?;
        let saved = async {
            let saved = trees.save_whole(project, aside, &copy.chat).await?;
            let is_same = trees.comes_back(project, aside, &saved, &tried).await?;
            Ok::<_, AwayError>(is_same.then_some(saved))
        }
        .await;
        trees.clear(project, &tried).await?;
        let saved = saved.unwrap_or_else(|error| {
            tracing::warn!(%error, chat = copy.chat, "a kept copy can't be saved");
            None
        });
        Ok(RemovedCopy {
            copy: copy.clone(),
            saved: saved.ok_or(NotCleared::Held(HeldWork::NotWhole))?,
            at_ms: now_ms(),
            is_clear: false,
        })
    }

    pub async fn bring_back(&self, chat: &str, who: &str) -> Result<(), NotBroughtBack> {
        let lock = self.locks.of(chat);
        let _held = lock.lock().await;
        self.settle_removed(chat).await?;
        let Some(removed) = self.records.read_removed(chat)? else {
            return Err(NotBroughtBack::NotRemoved);
        };
        let copy = removed.copy.clone();
        let gone = gone(&removed);
        let back = self.brings(removed, who).await;
        if let Err(why) = &back {
            let why = match why {
                NotBroughtBack::NoProject => "its project is gone".to_owned(),
                NotBroughtBack::FolderTaken => "another folder is in its place".to_owned(),
                NotBroughtBack::Failed(error) => error.to_string(),
                NotBroughtBack::NotRemoved => return back,
            };
            let moved = (gone.as_str(), gone.as_str());
            self.note(&copy, "copy_brought_back", moved, "asked", Some(why), who)?;
        }
        back
    }

    async fn brings(&self, mut removed: RemovedCopy, who: &str) -> Result<(), NotBroughtBack> {
        let (trees, copy) = (&self.worktrees, removed.copy.clone());
        let (project, chat) = (&copy.project, copy.chat.as_str());
        if !trees.is_there(project).await? || !trees.has_saved(project, &removed.saved).await? {
            return Err(NotBroughtBack::NoProject);
        }
        if trees.is_taken(&copy.folder).await? {
            return Err(NotBroughtBack::FolderTaken);
        }
        removed.is_clear = false;
        self.records.save_removed(&removed)?;
        let aside = self.aside(chat);
        let made = trees
            .make_saved(project, &aside, &copy.branch, &removed.saved)
            .await
            .and_then(|()| self.note_removal(&removed, "copy_brought_back", true, "asked", who))
            .and_then(|()| self.records.keep(&copy));
        let made = match made {
            Ok(()) => trees.move_folder(project, &aside, &copy.folder).await,
            Err(error) => Err(error),
        };
        if let Err(error) = made {
            let is_taken = trees.is_taken(&copy.folder).await?;
            self.records.remove_kept(chat)?;
            if let Err(stays) = self.finish_clearing(&mut removed).await {
                tracing::warn!(%stays, chat, "a copy that did not come back is not cleared yet");
            }
            return Err(match is_taken {
                true => NotBroughtBack::FolderTaken,
                false => error.into(),
            });
        }
        if let Err(error) = self.forget_removed(chat, project).await {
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
        let removed = self.records.read_removed(chat)?;
        let Some(copy) = self.records.read_kept(chat)? else {
            return match removed {
                Some(mut removed) if !removed.is_clear => self.finish_clearing(&mut removed).await,
                _ => Ok(()),
            };
        };
        let (trees, aside) = (&self.worktrees, self.aside(chat));
        if trees.is_there(&aside).await? {
            trees
                .move_folder(&copy.project, &aside, &copy.folder)
                .await?;
            trees.clear(&copy.project, &self.tried(chat)).await?;
            if let Some(removed) = &removed {
                let cause = "Nessa did not get to the end of it";
                let noted = self.note_removal(removed, "copy_brought_back", true, cause, NESSA);
                if let Err(error) = noted {
                    tracing::warn!(%error, chat, "that a copy went back is not written down");
                }
            }
            return self.forget_removed(chat, &copy.project).await;
        }
        let Some(mut removed) = removed else {
            return Ok(());
        };
        if trees.is_there(&copy.folder).await? {
            return self.forget_removed(chat, &copy.project).await;
        }
        let cause = "its folder was removed";
        self.note_removal(&removed, "copy_removed", false, cause, NESSA)?;
        self.records.remove_kept(chat)?;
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
        let aside = self.aside(&copy.chat);
        self.worktrees.clear(&copy.project, &aside).await?;
        removed.is_clear = true;
        self.records.save_removed(removed)
    }

    fn note_removal(
        &self,
        removed: &RemovedCopy,
        action: &'static str,
        comes_back: bool,
        cause: &str,
        who: &str,
    ) -> Result<(), AwayError> {
        let copy = &removed.copy;
        let there = format!("{}; kept", super::standing(copy));
        let gone = gone(removed);
        let moved = if comes_back {
            (gone.as_str(), there.as_str())
        } else {
            (there.as_str(), gone.as_str())
        };
        self.note(copy, action, moved, cause, None, who)
    }
}
