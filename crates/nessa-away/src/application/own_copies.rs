mod by_itself;
mod clear_up;
mod combine;
mod databases;
mod removed;
mod work;

pub use by_itself::{LONGEST_BY_ITSELF, MOST_BYTES_BY_ITSELF, MOST_FILES_BY_ITSELF};
pub use clear_up::QUIET_FOR_MS;
pub use combine::{AskedTurn, CombineAsks, Press, StillOpen};
pub use databases::{NotSetBack, LONGEST_FOR_DATABASES, MOST_DATABASES_COPIED};
pub use removed::{CopyListed, CopyLook, CopyStands, NotBroughtBack, NotCleared};
pub use work::{NotDone, WorkDone, WorkStands, WorkStart};

use super::{
    aways::{now_ms, NESSA},
    in_time,
    locks::Locks,
    server_copies::ServerCopies,
    AwayAudit, Cleared, CopyRecords, DroppedBranch, Filling, GatewayChoice, HeldWork, Project,
    Setups, ThreadStands, Threads, Worktrees,
};
use crate::domain::{own_branch_of, AwayError, AwayEvent, OwnCopy};
use nessa_databases_talk::ProjectDatabases;
use nessa_timer::again::contained;
use nessa_timer::clock;
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, OnceLock, PoisonError},
    time::Duration,
};

const HERE: &str = "here";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AskForStart {
    pub chat: String,
    pub folder: Option<PathBuf>,
    pub base: Option<StartsFrom>,
    pub about: Option<String>,
    pub who: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StartsFrom {
    Branch { branch: String, own_copy: bool },
    ByItself,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NotStarted {
    NotARepository,
    BranchNotFound,
    FolderOnOtherBranch,
    Failed(AwayError),
    LeftBehind(AwayError),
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
    sharing: Arc<GatewayChoice>,
    chats: OnceLock<Arc<dyn Threads>>,
    setups: OnceLock<Arc<Setups>>,
    databases: OnceLock<Arc<dyn ProjectDatabases>>,
    servers: OnceLock<Arc<ServerCopies>>,
    clears_up: OnceLock<Arc<GatewayChoice>>,
    locks: Locks,
    repositories: Locks,
    told: Mutex<HashMap<String, (String, bool)>>,
    longest_by_itself: Duration,
}

impl OwnCopies {
    pub fn new(
        root: PathBuf,
        worktrees: Arc<dyn Worktrees>,
        records: Arc<dyn CopyRecords>,
        audit: Arc<dyn AwayAudit>,
        sharing: Arc<GatewayChoice>,
    ) -> Self {
        Self {
            root,
            worktrees,
            records,
            audit,
            sharing,
            chats: OnceLock::new(),
            setups: OnceLock::new(),
            databases: OnceLock::new(),
            servers: OnceLock::new(),
            clears_up: OnceLock::new(),
            locks: Locks::default(),
            repositories: Locks::default(),
            told: Mutex::default(),
            longest_by_itself: LONGEST_BY_ITSELF,
        }
    }

    pub fn waiting_at_most(mut self, longest: Duration) -> Self {
        self.longest_by_itself = longest;
        self
    }

    pub fn bind_chats(&self, chats: Arc<dyn Threads>) {
        let _ = self.chats.set(chats);
    }

    pub fn bind_setups(&self, setups: Arc<Setups>) {
        let _ = self.setups.set(setups);
    }

    pub fn bind_databases(&self, databases: Arc<dyn ProjectDatabases>) {
        let _ = self.databases.set(databases);
    }

    pub fn bind_servers(&self, servers: Arc<ServerCopies>) {
        let _ = self.servers.set(servers);
    }

    pub fn setups(&self) -> Option<&Arc<Setups>> {
        self.setups.get()
    }

    pub fn of(&self, chat: &str) -> Result<Option<OwnCopy>, AwayError> {
        Ok(self.records.read(chat)?.filter(|copy| copy.is_made))
    }

    pub fn folder(&self, chat: &str) -> Result<Option<PathBuf>, AwayError> {
        Ok(self.of(chat)?.map(|copy| copy.folder.join(copy.within)))
    }

    pub fn keeps(&self, chat: &str) -> Result<bool, AwayError> {
        Ok(self.records.read(chat)?.is_some())
    }

    pub async fn start(&self, ask: AskForStart) -> Result<(), NotStarted> {
        let lock = self.locks.of(&ask.chat);
        let _held = lock.lock().await;
        self.ends_as_kept(&ask.chat)?;
        let Some(base) = ask.base.clone() else {
            return Ok(self.has_no_copy(&ask.chat, &ask.who).await?);
        };
        let StartsFrom::Branch { branch, own_copy } = base else {
            return self.starts_by_itself(ask).await;
        };
        let folder = ask.folder.as_deref().ok_or(NotStarted::NotARepository)?;
        let project = self.worktrees.project(folder).await?;
        let (root, within) = (&project.root, &project.within);
        if !self.worktrees.has_branch(root, &branch).await?
            || !self.worktrees.has_folder(root, &branch, within).await?
        {
            return Err(NotStarted::BranchNotFound);
        }
        if !own_copy {
            let there = self.worktrees.branch_there(&project.root).await?;
            if there.as_ref() != Some(&branch) {
                return Err(NotStarted::FolderOnOtherBranch);
            }
            return Ok(self.has_no_copy(&ask.chat, &ask.who).await?);
        }
        let copy = self.copy_for(&ask, project, branch).await?;
        if let Some(mut kept) = self.records.read(&copy.chat)? {
            let is_the_same = kept.project == copy.project && kept.from == copy.from;
            if kept.is_made && is_the_same && self.worktrees.is_there(&kept.folder).await? {
                if !self
                    .worktrees
                    .is_there(&kept.folder.join(&copy.within))
                    .await?
                {
                    return Err(NotStarted::BranchNotFound);
                }
                kept.within = copy.within;
                return Ok(self.records.save(&kept)?);
            }
            self.make_way(&kept, "it is asked for again", &copy.made_by)
                .await?;
        }
        let tip = format!("refs/heads/{}", copy.from);
        self.make(copy, &tip, None).await
    }

    async fn copy_for(
        &self,
        ask: &AskForStart,
        project: Project,
        from: String,
    ) -> Result<OwnCopy, AwayError> {
        let chat = ask.chat.clone();
        let (root, begun_in) = match self.project_of(&project.root).await? {
            Some(lasting) => (lasting, Some(project.root)),
            None => (project.root, None),
        };
        Ok(OwnCopy {
            project: root,
            begun_in,
            within: project.within,
            from,
            branch: own_branch_of(&chat, ask.about.as_deref()),
            folder: self.root.join(&chat),
            made_by: ask.who.clone(),
            is_made: false,
            steps: Vec::new(),
            taken_in: None,
            databases: None,
            quiet_since_ms: None,
            chat,
        })
    }

    async fn project_of(&self, root: &Path) -> Result<Option<PathBuf>, AwayError> {
        let among_copies = root.parent().and_then(Path::file_name) == self.root.file_name();
        let named = root.file_name().and_then(|name| name.to_str());
        let Some(chat) = named.filter(|_| among_copies) else {
            return Ok(None);
        };
        let Some(copy) = self.of(chat)? else {
            return Ok(None);
        };
        let there = self.worktrees.project(&copy.folder).await?;
        Ok((there.root == root).then_some(copy.project))
    }

    async fn has_no_copy(&self, chat: &str, who: &str) -> Result<(), AwayError> {
        match self.records.read(chat)? {
            Some(kept) => {
                let cause = "no worktree is asked for now";
                self.make_way(&kept, cause, who).await
            }
            None => Ok(()),
        }
    }

    async fn make_way(&self, kept: &OwnCopy, cause: &str, who: &str) -> Result<(), AwayError> {
        if self.ends_as_kept(&kept.chat)? {
            return Ok(());
        }
        let chats = self.chats.get().ok_or(AwayError::AtWork)?;
        match chats.stands(&kept.chat).await? {
            ThreadStands::NeverMade | ThreadStands::BeingMade => {
                self.no_chat_has(kept, cause, who).await
            }
            ThreadStands::Deleted => self.forget(kept).await,
            ThreadStands::Open
            | ThreadStands::Closed
            | ThreadStands::Moves
            | ThreadStands::Deleting => Err(AwayError::AtWork),
        }
    }

    async fn make(
        &self,
        mut copy: OwnCopy,
        commit: &str,
        longest: Option<Duration>,
    ) -> Result<(), NotStarted> {
        let ends = || longest.map(|longest| clock::now() + longest);
        self.settle_removed(&copy.chat).await?;
        if let Some(kept) = self.records.read_kept(&copy.chat)? {
            self.end_if_gone(&kept).await?;
        }
        let looks = self
            .worktrees
            .is_free(&copy.project, &copy.folder, &copy.branch);
        let is_free = in_time(ends(), looks).await?;
        if !is_free || self.records.read_removed(&copy.chat)?.is_some() {
            return Err(AwayError::Git(format!(
                "there is already a folder {} or a branch {}",
                copy.folder.display(),
                copy.branch
            ))
            .into());
        }
        self.records.save(&copy)?;
        let until = ends();
        let how = Filling {
            longest,
            shares: self.sharing.is_on_now(),
        };
        let made = self
            .worktrees
            .make_from(&copy.project, &copy.folder, &copy.branch, commit, how)
            .await;
        let made = match made {
            Ok(()) => {
                let why = ("the chat's worktree was made", copy.made_by.as_str());
                self.copy_databases(&copy, &copy.folder, until, why).await
            }
            Err(error) => Err(error),
        };
        let made = made.map(|databases| copy.databases = databases);
        copy.is_made = made.is_ok();
        let kept = made.and_then(|()| self.records.save(&copy)).and_then(|()| {
            let after = standing(&copy);
            let moved = ("none", after.as_str());
            self.note(&copy, "copy_made", moved, "asked", None, &copy.made_by)
        });
        if let Err(error) = kept {
            let cause = error.to_string();
            let takes_back = self.take_back(&copy, &cause, &copy.made_by);
            if let Err(stays) = in_time(ends(), takes_back).await {
                tracing::warn!(%stays, chat = copy.chat, "a chat's own copy was not cleaned up");
                return Err(NotStarted::LeftBehind(error));
            }
            return Err(NotStarted::Failed(error));
        }
        if let Some(setups) = self.setups.get() {
            if let Err(error) = setups.begin(&copy).await {
                tracing::warn!(%error, chat = copy.chat, "a chat's own copy is not set up");
            }
        }
        Ok(())
    }

    async fn ends_setup(&self, chat: &str) -> Result<(), AwayError> {
        match self.setups.get() {
            Some(setups) => setups.end(chat).await,
            None => Ok(()),
        }
    }

    async fn take_back(&self, copy: &OwnCopy, cause: &str, who: &str) -> Result<(), AwayError> {
        self.ends_setup(&copy.chat).await?;
        let gone = self
            .worktrees
            .undo(&copy.project, &copy.folder, &copy.branch)
            .await;
        let left = match gone {
            Ok(()) => Left::ended("none"),
            Err(error) if self.worktrees.is_there(&copy.folder).await == Ok(false) => {
                Left::failed(branch_only(copy), error)
            }
            Err(error) => Left::failed(standing(copy), error),
        };
        self.let_go(copy, "copy_taken_back", cause, left, who, |records| {
            records.remove(&copy.chat)
        })
    }

    async fn no_chat_has(&self, copy: &OwnCopy, cause: &str, who: &str) -> Result<(), AwayError> {
        if !copy.is_made {
            return self.take_back(copy, cause, who).await;
        }
        self.ends_setup(&copy.chat).await?;
        let (trees, project, folder) = (&self.worktrees, &copy.project, &copy.folder);
        let home = trees.home(project, folder).await;
        let left = match trees.remove_when_saved(project, folder).await {
            Ok(Cleared::Stays(work)) => return self.keep(copy, cause, work, who),
            Err(error) => Left::failed(standing(copy), error),
            Ok(Cleared::Gone) => {
                match trees
                    .drop_branch_when_saved(&home, folder, &copy.branch)
                    .await
                {
                    Ok(DroppedBranch::Gone) => Left::ended("none"),
                    Ok(DroppedBranch::Stays) => Left::ended(branch_only(copy)),
                    Ok(DroppedBranch::NoRepository) => {
                        Left::ended(format!("{}; repository=none", branch_only(copy)))
                    }
                    Err(error) => Left::failed(branch_only(copy), error),
                }
            }
        };
        self.let_go(copy, "copy_taken_back", cause, left, who, |records| {
            records.remove(&copy.chat)
        })
    }

    fn keep(
        &self,
        copy: &OwnCopy,
        cause: &str,
        work: HeldWork,
        who: &str,
    ) -> Result<(), AwayError> {
        let cause = format!("{cause}; {}", work.why());
        let left = Left::ended(format!("{}; kept", standing(copy)));
        self.let_go(copy, "copy_kept", &cause, left, who, |records| {
            records.keep(copy)
        })
    }

    fn ends_as_kept(&self, chat: &str) -> Result<bool, AwayError> {
        let is_kept = self.records.read_kept(chat)?.is_some();
        if is_kept {
            self.records.remove(chat)?;
        }
        Ok(is_kept)
    }

    async fn end_if_gone(&self, kept: &OwnCopy) -> Result<bool, AwayError> {
        if self.worktrees.is_there(&self.place_of(kept).await?).await? {
            return Ok(false);
        }
        let cause = "its folder was removed";
        let left = Left::ended("folder=none");
        self.let_go(kept, "copy_gone", cause, left, NESSA, |records| {
            records.remove_kept(&kept.chat)
        })?;
        Ok(true)
    }

    fn let_go(
        &self,
        copy: &OwnCopy,
        action: &'static str,
        cause: &str,
        left: Left,
        who: &str,
        end: impl FnOnce(&dyn CopyRecords) -> Result<(), AwayError>,
    ) -> Result<(), AwayError> {
        let before = standing(copy);
        let failure = left.failure.as_ref().map(ToString::to_string);
        let told = (left.after.clone(), failure.is_some());
        let mut last_told = self.told.lock().unwrap_or_else(PoisonError::into_inner);
        if last_told.get(&copy.chat) != Some(&told) {
            self.note(copy, action, (&before, &left.after), cause, failure, who)?;
            last_told.insert(copy.chat.clone(), told);
        }
        if let Some(error) = left.failure {
            return Err(error);
        }
        end(self.records.as_ref())?;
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
        for copy in readable(self.records.all(), "own copies") {
            match contained(self.look_at(&copy.chat)).await {
                Ok(Ok(_)) => {}
                Ok(Err(error)) => {
                    tracing::warn!(%error, chat = copy.chat, "a chat's own copy is looked at again later");
                }
                Err(crash) => {
                    tracing::error!(%crash, chat = copy.chat, "looking at a chat's own copy crashed; it is looked at again later");
                }
            }
        }
        let mut is_first = true;
        for copy in readable(self.records.all_kept(), "kept copies") {
            match contained(self.look_at_kept(&copy.chat, is_first)).await {
                Ok(Ok(took_long)) => is_first &= !took_long,
                Err(crash) => {
                    tracing::error!(%crash, chat = copy.chat, "looking at a kept copy crashed; it is looked at again later");
                }
                Ok(Err(error)) => {
                    tracing::warn!(%error, chat = copy.chat, "a kept copy is looked at again later");
                }
            }
        }
        let removed = match self.records.all_removed() {
            Ok((removed, _)) => removed,
            Err(error) => {
                tracing::warn!(%error, "the removed copies can't be read");
                return;
            }
        };
        for removed in removed {
            let chat = &removed.copy.chat;
            match contained(self.look_at_removed(chat)).await {
                Ok(Ok(_)) => {}
                Ok(Err(error)) => {
                    tracing::warn!(%error, chat, "a removed copy is looked at again later");
                }
                Err(crash) => {
                    tracing::error!(%crash, chat, "looking at a removed copy crashed; it is looked at again later");
                }
            }
        }
        self.look_at_servers().await;
    }

    async fn look_at_servers(&self) {
        let Some(servers) = self.servers.get() else {
            return;
        };
        for chat in servers.chats() {
            let lock = self.locks.of(&chat);
            let Ok(_held) = lock.try_lock() else {
                continue;
            };
            let has_a_worktree = || -> Result<bool, AwayError> {
                let is_there = self.records.read(&chat)?.is_some();
                Ok(is_there || self.records.read_kept(&chat)?.is_some())
            };
            let dropped = match has_a_worktree() {
                Ok(true) => continue,
                Ok(false) => {
                    let trees = self.worktrees.as_ref();
                    servers.drop_all(trees, &chat, NESSA).await
                }
                Err(error) => Err(error),
            };
            if let Err(error) = dropped {
                tracing::warn!(%error, chat, "its copies on database servers are looked at again later");
            }
        }
    }

    async fn look_at_kept(&self, chat: &str, is_first: bool) -> Result<bool, AwayError> {
        let lock = self.locks.of(chat);
        let Ok(_held) = lock.try_lock() else {
            return Ok(false);
        };
        self.settle_removed(chat).await?;
        let Some(kept) = self.records.read_kept(chat)? else {
            return Ok(false);
        };
        if self.end_if_gone(&kept).await? {
            return Ok(false);
        }
        self.clears_when_old(kept, is_first).await
    }

    async fn look_at(&self, chat: &str) -> Result<(), AwayError> {
        let lock = self.locks.of(chat);
        let Ok(_held) = lock.try_lock() else {
            return Ok(());
        };
        if let Err(error) = self.settle_later(chat).await {
            tracing::warn!(%error, chat, "whether a chat's work was carried through is looked at again later");
        }
        if let Some(setups) = self.setups.get() {
            setups.settle(chat).await?;
        }
        let (Some(copy), Some(chats)) = (self.records.read(chat)?, self.chats.get()) else {
            return Ok(());
        };
        if self.ends_as_kept(chat)? {
            return Ok(());
        }
        match chats.stands(chat).await? {
            ThreadStands::NeverMade => self.no_chat_has(&copy, "no chat came to it", NESSA).await,
            ThreadStands::Deleted => self.forget(&copy).await,
            ThreadStands::BeingMade
            | ThreadStands::Open
            | ThreadStands::Closed
            | ThreadStands::Moves
            | ThreadStands::Deleting => Ok(()),
        }
    }

    async fn forget(&self, copy: &OwnCopy) -> Result<(), AwayError> {
        self.settle_later(&copy.chat).await?;
        self.ends_setup(&copy.chat).await?;
        let cause = "the chat was deleted";
        let cleared = self
            .worktrees
            .remove_when_saved(&copy.project, &copy.folder)
            .await;
        let left = match cleared {
            Ok(Cleared::Stays(work)) => return self.keep(copy, cause, work, NESSA),
            Ok(Cleared::Gone) => Left::ended(branch_only(copy)),
            Err(error) => Left::failed(standing(copy), error),
        };
        self.let_go(copy, "copy_forgotten", cause, left, NESSA, |records| {
            records.remove(&copy.chat)
        })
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

struct Left {
    after: String,
    failure: Option<AwayError>,
}

impl Left {
    fn ended(after: impl Into<String>) -> Self {
        Self {
            after: after.into(),
            failure: None,
        }
    }

    fn failed(after: String, error: AwayError) -> Self {
        Self {
            after,
            failure: Some(error),
        }
    }
}

pub(super) fn readable<T>(read: Result<(Vec<T>, Vec<String>), AwayError>, what: &str) -> Vec<T> {
    let (copies, unreadable) = match read {
        Ok(all) => all,
        Err(error) => {
            tracing::warn!(%error, what, "these records can't be read");
            return Vec::new();
        }
    };
    for file in &unreadable {
        tracing::error!(file, what, "one of these records can't be read");
    }
    copies
}

fn branch_only(copy: &OwnCopy) -> String {
    format!("branch={}; from={}; folder=none", copy.branch, copy.from)
}

fn standing(copy: &OwnCopy) -> String {
    format!(
        "branch={}; from={}; folder={}",
        copy.branch,
        copy.from,
        copy.folder.display()
    )
}
