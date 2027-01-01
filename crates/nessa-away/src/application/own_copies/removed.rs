use super::{readable, OwnCopies, NESSA};
use crate::{
    application::{aways::now_ms, HeldWork},
    domain::{AwayError, OwnCopy, RemovedCopy, RemovedStep},
};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CopyStands {
    Used,
    Kept { goes_at_ms: Option<u64> },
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

#[derive(Clone, Copy)]
pub(super) struct Asked<'a> {
    pub(super) cause: &'a str,
    pub(super) who: &'a str,
}

const STOPPED: &str = "Nessa did not get to the end of it";

fn gone(removed: &RemovedCopy) -> String {
    let branch = super::branch_only(&removed.copy);
    format!("{branch}; saved={}", removed.saved.commit)
}

impl OwnCopies {
    pub async fn list(&self) -> Result<Vec<CopyListed>, AwayError> {
        let listed = |stands: CopyStands| {
            move |copy: OwnCopy| CopyListed {
                copy,
                stands: stands.clone(),
            }
        };
        let used = readable(Ok(self.records.all()?), "own copies");
        let mut kept = readable(Ok(self.records.all_kept()?), "kept copies");
        for copy in &mut kept {
            copy.folder = self.place_of(copy).await?;
        }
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
        let goes_at = self.when_kept_go();
        all.extend(kept.into_iter().map(|copy| CopyListed {
            stands: CopyStands::Kept {
                goes_at_ms: goes_at(&copy),
            },
            copy,
        }));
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
        let place = match is_kept {
            true => self.place_of(&copy).await?,
            false => copy.folder,
        };
        if !self.worktrees.is_there(&place).await? {
            return Ok(None);
        }
        let held_by = if is_kept {
            self.worktrees.cannot_be_saved(&place).await?
        } else {
            None
        };
        Ok(Some(CopyLook {
            frees_bytes: self.worktrees.frees(&place).await?,
            held_by,
        }))
    }

    fn aside(&self, chat: &str) -> PathBuf {
        self.root.with_file_name("moving").join(chat)
    }

    fn tried(&self, chat: &str) -> PathBuf {
        self.root.with_file_name("trying").join(chat)
    }

    pub(super) async fn place_of(&self, kept: &OwnCopy) -> Result<PathBuf, AwayError> {
        let aside = self.aside(&kept.chat);
        Ok(match self.worktrees.is_there(&aside).await? {
            true => aside,
            false => kept.folder.clone(),
        })
    }

    fn note_refusal(
        &self,
        chat: &str,
        action: &'static str,
        why: String,
        Asked { cause, who }: Asked<'_>,
    ) -> Result<(), AwayError> {
        let (copy, stands) = if let Some(kept) = self.records.read_kept(chat)? {
            let stands = format!("{}; kept", super::standing(&kept));
            (kept, stands)
        } else if let Some(removed) = self.records.read_removed(chat)? {
            let stands = gone(&removed);
            (removed.copy, stands)
        } else if let Some(used) = self.of(chat)? {
            let stands = super::standing(&used);
            (used, stands)
        } else {
            return Ok(());
        };
        let moved = (stands.as_str(), stands.as_str());
        self.note(&copy, action, moved, cause, Some(why), who)
    }

    pub async fn clear_kept(&self, chat: &str, who: &str) -> Result<(), NotCleared> {
        let lock = self.locks.of(chat);
        let _held = lock.lock().await;
        let asked = Asked {
            cause: "asked",
            who,
        };
        let cleared = self.clears_kept(chat, asked).await;
        if let Err(why) = &cleared {
            self.note_not_cleared(chat, why, asked)?;
        }
        cleared
    }

    pub(super) fn note_not_cleared(
        &self,
        chat: &str,
        why: &NotCleared,
        asked: Asked<'_>,
    ) -> Result<(), AwayError> {
        let why = match why {
            NotCleared::Held(work) => work.why().to_owned(),
            NotCleared::Failed(error) => error.to_string(),
            NotCleared::NotKept => "it is not a kept one".to_owned(),
        };
        self.note_refusal(chat, "copy_removed", why, asked)
    }

    async fn clears_kept(&self, chat: &str, asked: Asked<'_>) -> Result<(), NotCleared> {
        self.settle_removed(chat).await?;
        let Some(copy) = self.records.read_kept(chat)? else {
            return Err(NotCleared::NotKept);
        };
        if !self
            .worktrees
            .is_there(&self.place_of(&copy).await?)
            .await?
        {
            self.end_if_gone(&copy).await?;
            return Err(NotCleared::NotKept);
        }
        self.clears_away(&copy, asked, None).await
    }

    pub(super) async fn clears_away(
        &self,
        copy: &OwnCopy,
        Asked { cause, who }: Asked<'_>,
        last_change: Option<u64>,
    ) -> Result<(), NotCleared> {
        let (trees, chat) = (&self.worktrees, copy.chat.as_str());
        let (place, aside) = (self.place_of(copy).await?, self.aside(chat));
        if let Some(work) = trees.cannot_be_saved(&place).await? {
            return Err(NotCleared::Held(work));
        }
        if place != aside {
            trees.move_folder(&place, &aside).await?;
        }
        let saved = match self.saves(copy, &aside).await {
            Ok(removed) => {
                let still = self.is_still_old(copy, &aside, last_change).await;
                still.map(|()| removed)
            }
            Err(why) => Err(why),
        };
        let mut removed = match saved {
            Ok(removed) => removed,
            Err(why) => {
                self.settle_removed(chat).await?;
                return Err(why);
            }
        };
        let let_go = self
            .records
            .save_removed(&removed)
            .and_then(|()| self.note_removal(&removed, "copy_removed", false, cause, who))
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
        trees.takes_up(project, aside).await?;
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
            copy: OwnCopy {
                databases: None,
                quiet_since_ms: None,
                ..copy.clone()
            },
            saved: saved.ok_or(NotCleared::Held(HeldWork::NotWhole))?,
            at_ms: now_ms(),
            step: RemovedStep::Clears,
        })
    }

    pub async fn bring_back(&self, chat: &str, who: &str) -> Result<(), NotBroughtBack> {
        let lock = self.locks.of(chat);
        let _held = lock.lock().await;
        let back = self.brings(chat, who).await;
        if let Err(why) = &back {
            let why = match why {
                NotBroughtBack::NoProject => "its project is gone".to_owned(),
                NotBroughtBack::FolderTaken => "another folder is in its place".to_owned(),
                NotBroughtBack::Failed(error) => error.to_string(),
                NotBroughtBack::NotRemoved => "it is not a removed one".to_owned(),
            };
            let asked = Asked {
                cause: "asked",
                who,
            };
            self.note_refusal(chat, "copy_brought_back", why, asked)?;
        }
        back
    }

    async fn brings(&self, chat: &str, who: &str) -> Result<(), NotBroughtBack> {
        self.settle_removed(chat).await?;
        let Some(mut removed) = self.records.read_removed(chat)? else {
            return Err(NotBroughtBack::NotRemoved);
        };
        let (trees, mut copy) = (&self.worktrees, removed.copy.clone());
        let project = &removed.copy.project.clone();
        if !trees.is_there(project).await? || !trees.has_saved(project, &removed.saved).await? {
            return Err(NotBroughtBack::NoProject);
        }
        if trees.is_taken(&copy.folder).await? {
            return Err(NotBroughtBack::FolderTaken);
        }
        removed.step = RemovedStep::Builds;
        self.records.save_removed(&removed)?;
        let aside = self.aside(chat);
        let mut is_noted = false;
        let made = trees.make_saved(project, &aside, &copy.folder, &removed.saved);
        let made = match made.await {
            Ok(()) => {
                let why = ("the chat's worktree came back", who);
                self.copy_databases(&copy, &aside, None, why).await
            }
            Err(error) => Err(error),
        };
        let made = made
            .map(|databases| copy.databases = databases)
            .and_then(|()| {
                removed.step = RemovedStep::ComesBack;
                self.records.save_removed(&removed)
            })
            .and_then(|()| self.note_removal(&removed, "copy_brought_back", true, "asked", who))
            .and_then(|()| {
                is_noted = true;
                self.records.keep(&copy)
            });
        let made = match made {
            Ok(()) => trees.move_folder(&aside, &copy.folder).await,
            Err(error) => Err(error),
        };
        if let Err(error) = made {
            let is_taken = trees.is_taken(&copy.folder).await?;
            self.records.remove_kept(chat)?;
            if is_noted {
                let cause = format!("it did not come back: {error}");
                self.note_it_is_gone(&mut removed, &cause, who)?;
            } else {
                removed.step = RemovedStep::Clears;
                self.records.save_removed(&removed)?;
            }
            if let Err(stays) = self.finish_clearing(&mut removed).await {
                tracing::warn!(%stays, chat, "a copy that did not come back is not cleared yet");
            }
            return Err(match is_taken {
                true => NotBroughtBack::FolderTaken,
                false => error.into(),
            });
        }
        if let Err(error) = self.settle_removed(chat).await {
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
                Some(removed) => self.settle_gone(removed).await,
                None => Ok(()),
            };
        };
        let (trees, aside) = (&self.worktrees, self.aside(chat));
        let was_aside = trees.is_there(&aside).await?;
        if was_aside {
            if trees.is_taken(&copy.folder).await? {
                tracing::warn!(chat, "a kept copy waits, since its place is taken");
                return Ok(());
            }
            trees.clear(&copy.project, &self.tried(chat)).await?;
            if removed.is_none() {
                self.drops_saved(chat, &copy.project).await?;
            }
            trees.move_folder(&aside, &copy.folder).await?;
        } else if !trees.is_there(&copy.folder).await? {
            let Some(mut removed) = removed else {
                return Ok(());
            };
            removed.step = RemovedStep::ComesBack;
            self.records.save_removed(&removed)?;
            self.records.remove_kept(chat)?;
            self.note_it_is_gone(&mut removed, "its folder was removed", NESSA)?;
            return self.finish_clearing(&mut removed).await;
        }
        if let Err(error) = trees.takes_up(&copy.project, &copy.folder).await {
            tracing::warn!(%error, chat, "git does not know yet where a kept copy is");
            return Ok(());
        }
        let Some(removed) = removed else {
            return Ok(());
        };
        self.note_it_went_back(removed)?;
        self.drops_saved(chat, &copy.project).await?;
        self.records.remove_removed(chat)
    }

    fn note_it_went_back(&self, mut removed: RemovedCopy) -> Result<(), AwayError> {
        if removed.step == RemovedStep::ComesBack {
            return Ok(());
        }
        removed.step = RemovedStep::Clears;
        self.records.save_removed(&removed)?;
        self.note_removal(&removed, "copy_brought_back", true, STOPPED, NESSA)?;
        removed.step = RemovedStep::ComesBack;
        self.records.save_removed(&removed)
    }

    fn note_it_is_gone(
        &self,
        removed: &mut RemovedCopy,
        cause: &str,
        who: &str,
    ) -> Result<(), AwayError> {
        self.records.save_removed(removed)?;
        self.note_removal(removed, "copy_removed", false, cause, who)?;
        removed.step = RemovedStep::Clears;
        self.records.save_removed(removed)
    }

    async fn settle_gone(&self, mut removed: RemovedCopy) -> Result<(), AwayError> {
        match removed.step {
            RemovedStep::IsClear => return Ok(()),
            RemovedStep::Clears | RemovedStep::Builds => {}
            RemovedStep::ComesBack => self.note_it_is_gone(&mut removed, STOPPED, NESSA)?,
        }
        self.finish_clearing(&mut removed).await
    }

    async fn drops_saved(&self, chat: &str, project: &Path) -> Result<(), AwayError> {
        match self.worktrees.is_there(project).await? {
            true => self.worktrees.drop_saved(project, chat).await,
            false => Ok(()),
        }
    }

    async fn finish_clearing(&self, removed: &mut RemovedCopy) -> Result<(), AwayError> {
        let copy = &removed.copy;
        let aside = self.aside(&copy.chat);
        self.worktrees.clear(&copy.project, &aside).await?;
        removed.step = RemovedStep::IsClear;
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
