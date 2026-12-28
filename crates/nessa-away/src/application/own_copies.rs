use super::{
    aways::{now_ms, NESSA},
    keeper::JUST_MADE,
    locks::Locks,
    AwayAudit, CopyRecords, ThreadStands, Threads, Worktrees,
};
use crate::domain::{own_branch_of, AwayError, AwayEvent, OwnCopy};
use nessa_timer::clock;
use std::{
    collections::HashMap,
    path::PathBuf,
    sync::{Arc, Mutex, OnceLock, PoisonError},
    time::Duration,
};

const HERE: &str = "here";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AskForStart {
    pub chat: String,
    pub folder: Option<PathBuf>,
    pub branch: String,
    pub own_copy: bool,
    pub who: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NotStarted {
    NotARepository,
    BranchNotFound,
    FolderOnOtherBranch,
    Failed(AwayError),
}

impl From<AwayError> for NotStarted {
    fn from(error: AwayError) -> Self {
        match error {
            AwayError::NoProject | AwayError::NotGit => Self::NotARepository,
            AwayError::NoCommit => Self::BranchNotFound,
            error => Self::Failed(error),
        }
    }
}

pub struct OwnCopies {
    root: PathBuf,
    worktrees: Arc<dyn Worktrees>,
    records: Arc<dyn CopyRecords>,
    audit: Arc<dyn AwayAudit>,
    chats: OnceLock<Arc<dyn Threads>>,
    locks: Locks,
    told: Mutex<HashMap<String, (String, bool)>>,
}

impl OwnCopies {
    pub fn new(
        root: PathBuf,
        worktrees: Arc<dyn Worktrees>,
        records: Arc<dyn CopyRecords>,
        audit: Arc<dyn AwayAudit>,
    ) -> Self {
        Self {
            root,
            worktrees,
            records,
            audit,
            chats: OnceLock::new(),
            locks: Locks::default(),
            told: Mutex::default(),
        }
    }

    pub fn bind_chats(&self, chats: Arc<dyn Threads>) {
        let _ = self.chats.set(chats);
    }

    pub fn folder(&self, chat: &str) -> Result<Option<PathBuf>, AwayError> {
        let copy = self.records.read(chat)?.filter(|copy| copy.is_made);
        Ok(copy.map(|copy| copy.folder.join(copy.within)))
    }

    pub async fn start(&self, ask: AskForStart) -> Result<(), NotStarted> {
        let folder = ask.folder.as_deref().ok_or(NotStarted::NotARepository)?;
        let project = self.worktrees.project(folder).await?;
        let (root, within) = (&project.root, &project.within);
        if !self.worktrees.has_branch(root, &ask.branch).await?
            || !self.worktrees.has_folder(root, &ask.branch, within).await?
        {
            return Err(NotStarted::BranchNotFound);
        }
        if !ask.own_copy {
            let there = self.worktrees.branch_there(&project.root).await?;
            return match there.as_ref() == Some(&ask.branch) {
                true => Ok(()),
                false => Err(NotStarted::FolderOnOtherBranch),
            };
        }
        let lock = self.locks.of(&ask.chat);
        let _held = lock.lock().await;
        let copy = OwnCopy {
            project: project.root,
            within: project.within,
            from: ask.branch,
            branch: own_branch_of(&ask.chat),
            folder: self.root.join(&ask.chat),
            made_by: ask.who,
            made_at_ms: now_ms(),
            is_made: false,
            chat: ask.chat,
        };
        if let Some(mut kept) = self.records.read(&copy.chat)? {
            let is_the_same = kept.project == copy.project && kept.from == copy.from;
            if kept.is_made && is_the_same && kept.folder.is_dir() {
                kept.made_at_ms = copy.made_at_ms;
                return Ok(self.records.save(&kept)?);
            }
            self.take_back(&kept, "it is asked for again", &copy.made_by)
                .await?;
        }
        Ok(self.make(copy).await?)
    }

    async fn make(&self, mut copy: OwnCopy) -> Result<(), AwayError> {
        let is_free = self
            .worktrees
            .is_free(&copy.project, &copy.folder, &copy.branch)
            .await?;
        if !is_free {
            return Err(AwayError::Git(format!(
                "there is already a folder {} or a branch {}",
                copy.folder.display(),
                copy.branch
            )));
        }
        self.records.save(&copy)?;
        let made = self
            .worktrees
            .make_from(&copy.project, &copy.folder, &copy.branch, &copy.from)
            .await;
        copy.is_made = made.is_ok();
        copy.made_at_ms = now_ms();
        let kept = made.and_then(|()| self.records.save(&copy)).and_then(|()| {
            let after = standing(&copy);
            let moved = ("none", after.as_str());
            self.note(&copy, "copy_made", moved, "asked", None, &copy.made_by)
        });
        if let Err(error) = &kept {
            let cause = error.to_string();
            if let Err(stays) = self.take_back(&copy, &cause, &copy.made_by).await {
                tracing::warn!(%stays, chat = copy.chat, "a chat's own copy was not cleaned up");
            }
        }
        kept
    }

    async fn take_back(&self, copy: &OwnCopy, cause: &str, who: &str) -> Result<(), AwayError> {
        let gone = self
            .worktrees
            .undo(&copy.project, &copy.folder, &copy.branch)
            .await;
        let gone = gone.map(|()| "none".to_owned());
        self.let_go(copy, "copy_taken_back", cause, gone, who)
    }

    fn let_go(
        &self,
        copy: &OwnCopy,
        action: &'static str,
        cause: &str,
        left: Result<String, AwayError>,
        who: &str,
    ) -> Result<(), AwayError> {
        let before = standing(copy);
        let after = left.as_ref().unwrap_or(&before);
        let failure = left.as_ref().err().map(ToString::to_string);
        let told = (after.clone(), failure.is_some());
        let mut last_told = self.told.lock().unwrap_or_else(PoisonError::into_inner);
        if last_told.get(&copy.chat) != Some(&told) {
            self.note(copy, action, (&before, after), cause, failure, who)?;
            last_told.insert(copy.chat.clone(), told);
        }
        left?;
        self.records.remove(&copy.chat)?;
        last_told.remove(&copy.chat);
        Ok(())
    }

    pub async fn keep_looking(self: Arc<Self>, every: Duration) {
        loop {
            self.look().await;
            clock::sleep(every).await;
        }
    }

    pub async fn look(&self) {
        let (copies, unreadable) = match self.records.all() {
            Ok(all) => all,
            Err(error) => {
                tracing::warn!(%error, "the chats' own copies can't be read");
                return;
            }
        };
        for file in &unreadable {
            tracing::error!(file, "the record of a chat's own copy can't be read");
        }
        for copy in copies {
            if let Err(error) = self.look_at(&copy.chat).await {
                tracing::warn!(%error, chat = copy.chat, "a chat's own copy is looked at again later");
            }
        }
    }

    async fn look_at(&self, chat: &str) -> Result<(), AwayError> {
        let lock = self.locks.of(chat);
        let Ok(_held) = lock.try_lock() else {
            return Ok(());
        };
        let (Some(copy), Some(chats)) = (self.records.read(chat)?, self.chats.get()) else {
            return Ok(());
        };
        let age = Duration::from_millis(now_ms().saturating_sub(copy.made_at_ms));
        match chats.stands(chat).await? {
            ThreadStands::NeverMade if age < JUST_MADE => Ok(()),
            ThreadStands::NeverMade => self.take_back(&copy, "no chat came to it", NESSA).await,
            ThreadStands::Deleted => self.forget(&copy).await,
            ThreadStands::Open
            | ThreadStands::Closed
            | ThreadStands::Moves
            | ThreadStands::Deleting => Ok(()),
        }
    }

    async fn forget(&self, copy: &OwnCopy) -> Result<(), AwayError> {
        let removed = self
            .worktrees
            .remove_when_saved(&copy.project, &copy.folder)
            .await;
        let cause = match removed {
            Ok(false) => {
                "the chat was deleted; its folder stays, since it has work that no commit has"
            }
            _ => "the chat was deleted",
        };
        let left = removed.map(|is_gone| match is_gone {
            true => "none".to_owned(),
            false => standing(copy),
        });
        self.let_go(copy, "copy_forgotten", cause, left, NESSA)
    }

    fn note(
        &self,
        copy: &OwnCopy,
        action: &'static str,
        (before, after): (&str, &str),
        cause: &str,
        failure: Option<String>,
        who: &str,
    ) -> Result<(), AwayError> {
        self.audit.record(&AwayEvent {
            at_ms: now_ms(),
            thread: copy.chat.clone(),
            machine: HERE.into(),
            action: action.into(),
            before: before.to_owned(),
            after: after.to_owned(),
            cause: cause.to_owned(),
            failure: failure.map(Into::into),
            initiator: who.to_owned(),
        })
    }
}

fn standing(copy: &OwnCopy) -> String {
    format!(
        "branch={}; from={}; folder={}",
        copy.branch,
        copy.from,
        copy.folder.display()
    )
}
