use crate::domain::{
    AwayError, AwayEvent, AwayRecord, KnownMachine, LentKey, OwnCopy, RemovedCopy, SavedWork,
    ServerCopy, Setup, SetupAnswer, WhyMissing,
};
use async_trait::async_trait;
use nessa_agent_ports::agent_execution::executions::ExecutionUpdate;
use nessa_away_core::{Stands, Work};
use nessa_databases_talk::Secret;
use serde_json::Value;
use std::{
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};
use tokio::sync::watch;
use workspace_sdk::moving::IFolder;

#[async_trait]
pub trait Machines: Send + Sync {
    async fn known(&self) -> Result<Vec<KnownMachine>, AwayError>;
    async fn can_make(&self) -> Result<(), AwayError>;
    async fn stands(&self, id: &str) -> Result<Option<Stands>, AwayError>;
    async fn make(&self, id: &str, name: &str, who: &str) -> Result<(), AwayError>;
    async fn reach(&self, id: &str, who: &str) -> Result<Arc<dyn FarMachine>, AwayError>;
    async fn stop(&self, id: &str, who: &str) -> Result<bool, AwayError>;
    async fn delete(&self, id: &str, who: &str) -> Result<bool, AwayError>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AsksFor {
    Place,
    Message,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AskForSignIn {
    pub asks_for: AsksFor,
    pub thread: String,
    pub machine: Option<String>,
    pub made_for_it: bool,
    pub agent: String,
    pub who: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SignIn {
    ItsOwn,
    Lent { id: String, key: LentKey },
}

#[async_trait]
pub trait SignIns: Send + Sync {
    async fn is_there(&self, ask: &AskForSignIn) -> Result<(), AwayError>;
    async fn take(&self, ask: &AskForSignIn) -> Result<SignIn, AwayError>;
    async fn lent(
        &self,
        ask: &AskForSignIn,
        ended: Result<(), &'static str>,
    ) -> Result<(), AwayError>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CallsAs {
    Gateway,
    Window,
}

#[async_trait]
pub trait FarMachine: Send + Sync {
    async fn home(&self) -> Result<String, AwayError>;
    async fn folder(&self, root: &str) -> Result<Arc<dyn IFolder>, AwayError>;
    async fn call(&self, who: CallsAs, method: &str, params: Value) -> Result<Value, AwayError>;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MoveFailure {
    AskAgain(String),
    Stuck(String),
    Occupied(String),
    GiveUp(String),
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Opened {
    pub came_home: bool,
    pub told: Vec<String>,
}

#[async_trait]
pub trait Files: Send + Sync {
    async fn carry_out(
        &self,
        key: &str,
        home: &Path,
        far: &dyn IFolder,
    ) -> Result<Vec<String>, MoveFailure>;
    async fn carry_home(
        &self,
        key: &str,
        arrived: &str,
        far: &dyn IFolder,
        home: &Path,
    ) -> Result<Vec<String>, MoveFailure>;
    async fn give_up_out(&self, key: &str, home: &Path, far: &dyn IFolder)
        -> Result<(), AwayError>;
    async fn give_up_home(
        &self,
        key: &str,
        far: &dyn IFolder,
        home: &Path,
    ) -> Result<Option<PathBuf>, AwayError>;
    async fn open_again(&self, key: &str, was: Work, home: &Path) -> Result<Opened, AwayError>;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Project {
    pub root: PathBuf,
    pub within: PathBuf,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HeldWork {
    NoCommit,
    NoBranch,
    OtherRepository,
    GitAtWork,
    NotWhole,
}

impl HeldWork {
    pub fn why(self) -> &'static str {
        match self {
            Self::NoCommit => "its folder stays, since it has work that no commit has",
            Self::NoBranch => "its folder stays, since it is on a commit that no branch has",
            Self::OtherRepository => "its folder stays, since it holds another repository",
            Self::GitAtWork => "its folder stays, since Git had not finished something in it",
            Self::NotWhole => "its folder stays, since not all of it could be read or removed",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cleared {
    Gone,
    Stays(HeldWork),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DroppedBranch {
    Gone,
    Stays,
    NoRepository,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Merge<'a> {
    pub base: Option<&'a str>,
    pub ours: &'a str,
    pub theirs: &'a str,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Dividers {
    pub widths: Vec<usize>,
    pub marks: Vec<usize>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Combined {
    Tree(String),
    Conflict { tree: String, files: Vec<String> },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Moved {
    There,
    InTheWay(Vec<String>),
    OutElsewhere,
    GitAtWork,
    NoLongerFrom,
}

#[async_trait]
pub trait CarriesWork: Send + Sync {
    async fn is_not_whole(&self, folder: &Path) -> Result<Option<HeldWork>, AwayError>;
    async fn has_open_changes(&self, folder: &Path) -> Result<bool, AwayError>;
    async fn tree_with_open_changes(&self, folder: &Path) -> Result<Option<String>, AwayError>;
    async fn swap_branch(
        &self,
        project: &Path,
        branch: &str,
        from: &str,
        to: &str,
    ) -> Result<bool, AwayError>;
    async fn tip(&self, project: &Path, branch: &str) -> Result<Option<String>, AwayError>;
    async fn has_commit(&self, project: &Path, tip: &str, commit: &str) -> Result<bool, AwayError>;
    async fn shared(
        &self,
        project: &Path,
        one: &str,
        other: &str,
    ) -> Result<Option<String>, AwayError>;
    async fn combine(&self, project: &Path, merge: Merge<'_>) -> Result<Combined, AwayError>;
    async fn marked(
        &self,
        folder: &Path,
        saved: Option<&str>,
        sides: [&str; 2],
    ) -> Result<Vec<String>, AwayError>;
    async fn dividers(
        &self,
        folder: &Path,
        commit: &str,
        sides: [&str; 2],
    ) -> Result<Dividers, AwayError>;
    async fn commit(
        &self,
        project: &Path,
        tree: &str,
        parents: &[&str],
        message: &str,
    ) -> Result<String, AwayError>;
    async fn move_branch(
        &self,
        project: &Path,
        branch: &str,
        from: &str,
        to: &str,
    ) -> Result<Moved, AwayError>;
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Holds {
    pub files: usize,
    pub bytes: u64,
    pub has_submodules: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Filling {
    pub longest: Option<Duration>,
    pub shares: bool,
}

#[async_trait]
pub trait KeepsRemoved: Send + Sync {
    async fn frees(&self, folder: &Path) -> Result<u64, AwayError>;
    async fn last_change_ms(&self, folder: &Path) -> Result<u64, AwayError>;
    async fn has_one_of(&self, folder: &Path, others: Vec<PathBuf>) -> Result<bool, AwayError>;
    async fn cannot_be_saved(&self, folder: &Path) -> Result<Option<HeldWork>, AwayError>;
    async fn save_whole(
        &self,
        project: &Path,
        folder: &Path,
        name: &str,
    ) -> Result<SavedWork, AwayError>;
    async fn comes_back(
        &self,
        project: &Path,
        folder: &Path,
        saved: &SavedWork,
        tried: &Path,
    ) -> Result<bool, AwayError>;
    async fn is_taken(&self, folder: &Path) -> Result<bool, AwayError>;
    async fn move_folder(&self, from: &Path, to: &Path) -> Result<(), AwayError>;
    async fn takes_up(&self, project: &Path, folder: &Path) -> Result<(), AwayError>;
    async fn has_saved(&self, project: &Path, saved: &SavedWork) -> Result<bool, AwayError>;
    async fn make_saved(
        &self,
        project: &Path,
        folder: &Path,
        lands: &Path,
        saved: &SavedWork,
    ) -> Result<(), AwayError>;
    async fn drop_saved(&self, project: &Path, name: &str) -> Result<(), AwayError>;
    async fn clear(&self, project: &Path, folder: &Path) -> Result<(), AwayError>;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FoundDatabase {
    pub path: String,
    pub stays_away: Option<WhyMissing>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FoundServer {
    pub source: String,
    pub host: String,
    pub port: String,
    pub name: String,
    pub copy: Option<String>,
    pub address: Option<Secret>,
}

#[async_trait]
pub trait FillsDatabases: Send + Sync {
    async fn servers_named(
        &self,
        project: &Path,
        folder: &Path,
        lands: &Path,
    ) -> Result<Vec<FoundServer>, AwayError>;
    fn address_of_server(&self, copy: &ServerCopy) -> Option<Secret>;
    async fn databases_missing(
        &self,
        project: &Path,
        folder: &Path,
        lands: &Path,
        paths: &[String],
    ) -> Result<Vec<FoundDatabase>, AwayError>;
    async fn makes_room(&self, folder: &Path) -> Result<PathBuf, WhyMissing>;
    async fn put_database(&self, made: &Path, folder: &Path, path: &str) -> Result<(), WhyMissing>;
    async fn clears_room(&self, room: &Path) -> Result<(), AwayError>;
}

#[async_trait]
pub trait Worktrees: CarriesWork + KeepsRemoved + FillsDatabases {
    async fn holds(&self, project: &Path, branch: &str) -> Result<Holds, AwayError>;
    async fn is_free(&self, project: &Path, folder: &Path, branch: &str)
        -> Result<bool, AwayError>;
    async fn project(&self, folder: &Path) -> Result<Project, AwayError>;
    async fn make(&self, project: &Path, folder: &Path, branch: &str) -> Result<(), AwayError>;
    async fn has_branch(&self, project: &Path, branch: &str) -> Result<bool, AwayError>;
    async fn has_folder(
        &self,
        project: &Path,
        branch: &str,
        within: &Path,
    ) -> Result<bool, AwayError>;
    async fn branch_there(&self, project: &Path) -> Result<Option<String>, AwayError>;
    async fn make_from(
        &self,
        project: &Path,
        folder: &Path,
        branch: &str,
        from: &str,
        how: Filling,
    ) -> Result<(), AwayError>;
    async fn is_there(&self, folder: &Path) -> Result<bool, AwayError>;
    async fn undo(&self, project: &Path, folder: &Path, branch: &str) -> Result<(), AwayError>;
    async fn remove_when_saved(&self, project: &Path, folder: &Path) -> Result<Cleared, AwayError>;
    async fn home(&self, project: &Path, folder: &Path) -> PathBuf;
    async fn drop_branch_when_saved(
        &self,
        home: &Path,
        folder: &Path,
        branch: &str,
    ) -> Result<DroppedBranch, AwayError>;
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AwayList {
    pub records: Vec<AwayRecord>,
    pub unreadable: Vec<String>,
}

pub trait AwayRecords: Send + Sync {
    fn list(&self) -> Result<AwayList, AwayError>;
    fn read(&self, thread: &str) -> Result<Option<AwayRecord>, AwayError>;
    fn save(&self, record: &AwayRecord) -> Result<(), AwayError>;
    fn remove(&self, thread: &str) -> Result<(), AwayError>;
}

pub trait CopyRecords: Send + Sync {
    fn all(&self) -> Result<(Vec<OwnCopy>, Vec<String>), AwayError>;
    fn read(&self, chat: &str) -> Result<Option<OwnCopy>, AwayError>;
    fn save(&self, copy: &OwnCopy) -> Result<(), AwayError>;
    fn remove(&self, chat: &str) -> Result<(), AwayError>;
    fn keep(&self, copy: &OwnCopy) -> Result<(), AwayError>;
    fn all_kept(&self) -> Result<(Vec<OwnCopy>, Vec<String>), AwayError>;
    fn read_kept(&self, chat: &str) -> Result<Option<OwnCopy>, AwayError>;
    fn remove_kept(&self, chat: &str) -> Result<(), AwayError>;
    fn all_removed(&self) -> Result<(Vec<RemovedCopy>, Vec<String>), AwayError>;
    fn read_removed(&self, chat: &str) -> Result<Option<RemovedCopy>, AwayError>;
    fn save_removed(&self, removed: &RemovedCopy) -> Result<(), AwayError>;
    fn remove_removed(&self, chat: &str) -> Result<(), AwayError>;
}

pub trait SavedChoice: Send + Sync {
    fn read(&self) -> Result<Option<bool>, AwayError>;
    fn save(&self, is_on: bool) -> Result<(), AwayError>;
}

pub trait SetupRecords: Send + Sync {
    fn read(&self, chat: &str) -> Result<Option<Setup>, AwayError>;
    fn save(&self, setup: &Setup) -> Result<(), AwayError>;
    fn remove(&self, chat: &str) -> Result<(), AwayError>;
    fn mark(&self, chat: &str) -> PathBuf;
    fn answer(&self, folder: &Path) -> Result<Option<SetupAnswer>, AwayError>;
    fn save_answer(&self, answer: &SetupAnswer) -> Result<(), AwayError>;
    fn answers(&self) -> Result<(Vec<SetupAnswer>, Vec<String>), AwayError>;
}

pub trait SetupFiles: Send + Sync {
    fn there<'a>(&self, folder: &Path, names: &[&'a str]) -> Result<Vec<&'a str>, AwayError>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RanTo {
    GoodEnd,
    BadEnd(Option<i32>),
    TimeLimit,
    NessaStop,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ran {
    pub to: RanTo,
    pub is_gone: bool,
    pub said: String,
}

#[async_trait]
pub trait RunsCommands: Send + Sync {
    async fn run(
        &self,
        command: &str,
        folder: &Path,
        mark: &Path,
        stop: watch::Receiver<bool>,
    ) -> Ran;
    async fn clear(&self, mark: &Path) -> Result<(), AwayError>;
}

pub trait AwayAudit: Send + Sync {
    fn record(&self, event: &AwayEvent) -> Result<(), AwayError>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThreadStands {
    Open,
    Closed,
    Deleting,
    Deleted,
    NeverMade,
    BeingMade,
    Moves,
}

#[async_trait]
pub trait Threads: Send + Sync {
    async fn stands(&self, thread: &str) -> Result<ThreadStands, AwayError>;
    async fn folders_lent(&self) -> Result<Vec<PathBuf>, AwayError>;
}

pub trait Told: Send + Sync {
    fn tell(&self, update: ExecutionUpdate);
}
