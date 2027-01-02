use super::saved_files::SavedFiles;
use crate::{
    application::{
        AwayAudit, CopyRecords, GatewayChoice, SavedChoice, ServerCopies, ServerCopyList,
    },
    domain::{
        AwayError, OwnCopy, OwnDatabase, OwnDatabases, RemovedCopy, RemovedStep, SavedWork,
        ServerCopy, SetBack, StepKind, StepState, TakenIn, WhyMissing, WorkStep,
    },
};
use nessa_databases_talk::ServerDatabases;
use serde::{Deserialize, Serialize};
use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Stored {
    chat: String,
    project: PathBuf,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    begun_in: Option<PathBuf>,
    within: PathBuf,
    from: String,
    branch: String,
    folder: PathBuf,
    made_by: String,
    is_made: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    steps: Vec<StoredStep>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    taken_in: Option<StoredTakenIn>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    databases: Option<StoredDatabases>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    quiet_since_ms: Option<u64>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct StoredTakenIn {
    commit: String,
    work: String,
    target: String,
    marked: Vec<String>,
    bare: Vec<String>,
    who: String,
    asked_in: String,
    presses: u32,
    needs_press: bool,
}

impl From<TakenIn> for StoredTakenIn {
    fn from(taken: TakenIn) -> Self {
        let TakenIn {
            commit,
            work,
            target,
            marked,
            bare,
            who,
            asked_in,
            presses,
            needs_press,
        } = taken;
        Self {
            commit,
            work,
            target,
            marked,
            bare,
            who,
            asked_in,
            presses,
            needs_press,
        }
    }
}

impl From<StoredTakenIn> for TakenIn {
    fn from(stored: StoredTakenIn) -> Self {
        Self {
            commit: stored.commit,
            work: stored.work,
            target: stored.target,
            marked: stored.marked,
            bare: stored.bare,
            who: stored.who,
            asked_in: stored.asked_in,
            presses: stored.presses,
            needs_press: stored.needs_press,
        }
    }
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum StoredKind {
    Save,
    TakeIn,
    Add,
    Undo,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum StoredState {
    Written,
    Landed,
    Noted,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct StoredStep {
    kind: StoredKind,
    before: String,
    after: String,
    who: String,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    by_itself: bool,
    state: StoredState,
}

impl From<WorkStep> for StoredStep {
    fn from(step: WorkStep) -> Self {
        let WorkStep {
            kind,
            before,
            after,
            who,
            by_itself,
            state,
        } = step;
        Self {
            kind: match kind {
                StepKind::Save => StoredKind::Save,
                StepKind::TakeIn => StoredKind::TakeIn,
                StepKind::Add => StoredKind::Add,
                StepKind::Undo => StoredKind::Undo,
            },
            before,
            after,
            who,
            by_itself,
            state: match state {
                StepState::Written => StoredState::Written,
                StepState::Landed => StoredState::Landed,
                StepState::Noted => StoredState::Noted,
            },
        }
    }
}

impl From<StoredStep> for WorkStep {
    fn from(stored: StoredStep) -> Self {
        Self {
            kind: match stored.kind {
                StoredKind::Save => StepKind::Save,
                StoredKind::TakeIn => StepKind::TakeIn,
                StoredKind::Add => StepKind::Add,
                StoredKind::Undo => StepKind::Undo,
            },
            before: stored.before,
            after: stored.after,
            who: stored.who,
            by_itself: stored.by_itself,
            state: match stored.state {
                StoredState::Written => StepState::Written,
                StoredState::Landed => StepState::Landed,
                StoredState::Noted => StepState::Noted,
            },
        }
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct StoredDatabases {
    found: Vec<StoredDatabase>,
    is_all: bool,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct StoredDatabase {
    path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    missing: Option<StoredWhyMissing>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    set_back: Option<StoredSetBack>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    is_on_a_server: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    name_there: Option<String>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct StoredSetBack {
    times: u32,
    is_over: bool,
    requests: Vec<String>,
}

#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum StoredWhyMissing {
    InUse,
    TooLarge,
    TooSlow,
    NoRoom,
    NotIgnored,
    NotLookedFor,
    Address,
    Failed,
    ServerOff,
    NotAllowed,
    NoProgram,
    Shared,
}

impl From<OwnDatabases> for StoredDatabases {
    fn from(OwnDatabases { found, is_all }: OwnDatabases) -> Self {
        let stored = |database: OwnDatabase| StoredDatabase {
            path: database.path,
            is_on_a_server: database.is_on_a_server,
            name_there: database.name_there.clone(),
            set_back: database.set_back.map(|back| StoredSetBack {
                times: back.times,
                is_over: back.is_over,
                requests: back.requests,
            }),
            missing: database.missing.map(|why| match why {
                WhyMissing::InUse => StoredWhyMissing::InUse,
                WhyMissing::TooLarge => StoredWhyMissing::TooLarge,
                WhyMissing::TooSlow => StoredWhyMissing::TooSlow,
                WhyMissing::NoRoom => StoredWhyMissing::NoRoom,
                WhyMissing::NotIgnored => StoredWhyMissing::NotIgnored,
                WhyMissing::NotLookedFor => StoredWhyMissing::NotLookedFor,
                WhyMissing::Address => StoredWhyMissing::Address,
                WhyMissing::Failed => StoredWhyMissing::Failed,
                WhyMissing::ServerOff => StoredWhyMissing::ServerOff,
                WhyMissing::NotAllowed => StoredWhyMissing::NotAllowed,
                WhyMissing::NoProgram => StoredWhyMissing::NoProgram,
                WhyMissing::Shared => StoredWhyMissing::Shared,
            }),
        };
        Self {
            found: found.into_iter().map(stored).collect(),
            is_all,
        }
    }
}

impl From<StoredDatabases> for OwnDatabases {
    fn from(StoredDatabases { found, is_all }: StoredDatabases) -> Self {
        let kept = |stored: StoredDatabase| OwnDatabase {
            path: stored.path,
            is_on_a_server: stored.is_on_a_server,
            name_there: stored.name_there,
            set_back: stored.set_back.map(|back| SetBack {
                times: back.times,
                is_over: back.is_over,
                requests: back.requests,
            }),
            missing: stored.missing.map(|why| match why {
                StoredWhyMissing::InUse => WhyMissing::InUse,
                StoredWhyMissing::TooLarge => WhyMissing::TooLarge,
                StoredWhyMissing::TooSlow => WhyMissing::TooSlow,
                StoredWhyMissing::NoRoom => WhyMissing::NoRoom,
                StoredWhyMissing::NotIgnored => WhyMissing::NotIgnored,
                StoredWhyMissing::NotLookedFor => WhyMissing::NotLookedFor,
                StoredWhyMissing::Address => WhyMissing::Address,
                StoredWhyMissing::Failed => WhyMissing::Failed,
                StoredWhyMissing::ServerOff => WhyMissing::ServerOff,
                StoredWhyMissing::NotAllowed => WhyMissing::NotAllowed,
                StoredWhyMissing::NoProgram => WhyMissing::NoProgram,
                StoredWhyMissing::Shared => WhyMissing::Shared,
            }),
        };
        Self {
            found: found.into_iter().map(kept).collect(),
            is_all,
        }
    }
}

impl From<OwnCopy> for Stored {
    fn from(copy: OwnCopy) -> Self {
        let OwnCopy {
            chat,
            project,
            begun_in,
            within,
            from,
            branch,
            folder,
            made_by,
            is_made,
            steps,
            taken_in,
            databases,
            quiet_since_ms,
        } = copy;
        Self {
            chat,
            project,
            begun_in,
            within,
            from,
            branch,
            folder,
            made_by,
            is_made,
            steps: steps.into_iter().map(Into::into).collect(),
            taken_in: taken_in.map(Into::into),
            databases: databases.map(Into::into),
            quiet_since_ms,
        }
    }
}

impl From<Stored> for OwnCopy {
    fn from(stored: Stored) -> Self {
        Self {
            chat: stored.chat,
            project: stored.project,
            begun_in: stored.begun_in,
            within: stored.within,
            from: stored.from,
            branch: stored.branch,
            folder: stored.folder,
            made_by: stored.made_by,
            is_made: stored.is_made,
            steps: stored.steps.into_iter().map(Into::into).collect(),
            taken_in: stored.taken_in.map(Into::into),
            databases: stored.databases.map(Into::into),
            quiet_since_ms: stored.quiet_since_ms,
        }
    }
}

fn read(files: &SavedFiles, chat: &str) -> Result<Option<OwnCopy>, AwayError> {
    Ok(files.read(chat)?.map(|stored: Stored| stored.into()))
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "snake_case", remote = "RemovedStep")]
enum StoredRemovedStep {
    Clears,
    Builds,
    ComesBack,
    IsClear,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct StoredRemoved {
    copy: Stored,
    head: String,
    branch: Option<String>,
    commit: String,
    at_ms: u64,
    #[serde(with = "StoredRemovedStep")]
    step: RemovedStep,
}

pub struct FileCopyRecords {
    chats: SavedFiles,
    kept: SavedFiles,
    removed: SavedFiles,
}

impl FileCopyRecords {
    pub fn new(root: PathBuf) -> Self {
        Self {
            kept: SavedFiles::new(root.join("kept")),
            removed: SavedFiles::new(root.join("removed")),
            chats: SavedFiles::new(root),
        }
    }
}

impl CopyRecords for FileCopyRecords {
    fn all(&self) -> Result<(Vec<OwnCopy>, Vec<String>), AwayError> {
        self.chats.all(|chat| self.read(chat))
    }

    fn read(&self, chat: &str) -> Result<Option<OwnCopy>, AwayError> {
        read(&self.chats, chat)
    }

    fn save(&self, copy: &OwnCopy) -> Result<(), AwayError> {
        self.chats.save(&copy.chat, &Stored::from(copy.clone()))
    }

    fn remove(&self, chat: &str) -> Result<(), AwayError> {
        self.chats.remove(chat)
    }

    fn keep(&self, copy: &OwnCopy) -> Result<(), AwayError> {
        self.kept.save(&copy.chat, &Stored::from(copy.clone()))?;
        self.remove(&copy.chat)
    }

    fn all_kept(&self) -> Result<(Vec<OwnCopy>, Vec<String>), AwayError> {
        self.kept.all(|chat| self.read_kept(chat))
    }

    fn read_kept(&self, chat: &str) -> Result<Option<OwnCopy>, AwayError> {
        read(&self.kept, chat)
    }

    fn remove_kept(&self, chat: &str) -> Result<(), AwayError> {
        self.kept.remove(chat)
    }

    fn all_removed(&self) -> Result<(Vec<RemovedCopy>, Vec<String>), AwayError> {
        self.removed.all(|chat| self.read_removed(chat))
    }

    fn read_removed(&self, chat: &str) -> Result<Option<RemovedCopy>, AwayError> {
        let stored: Option<StoredRemoved> = self.removed.read(chat)?;
        Ok(stored.map(|stored| RemovedCopy {
            copy: stored.copy.into(),
            saved: SavedWork {
                head: stored.head,
                branch: stored.branch,
                commit: stored.commit,
            },
            at_ms: stored.at_ms,
            step: stored.step,
        }))
    }

    fn save_removed(&self, removed: &RemovedCopy) -> Result<(), AwayError> {
        let RemovedCopy {
            copy,
            saved,
            at_ms,
            step,
        } = removed.clone();
        let stored = StoredRemoved {
            copy: copy.into(),
            head: saved.head,
            branch: saved.branch,
            commit: saved.commit,
            at_ms,
            step,
        };
        self.removed.save(&removed.copy.chat, &stored)
    }

    fn remove_removed(&self, chat: &str) -> Result<(), AwayError> {
        self.removed.remove(chat)
    }
}

const DISK_SHARING: &str = "disk-sharing";
const CLEARING_UP: &str = "clearing-up";

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct StoredChoice {
    is_on: bool,
}

pub struct FileChoice {
    name: &'static str,
    settings: SavedFiles,
}

impl FileChoice {
    fn new(name: &'static str, root: &Path) -> Self {
        Self {
            name,
            settings: SavedFiles::new(root.to_owned()),
        }
    }

    pub fn shares_disk_space(root: &Path) -> Self {
        Self::new(DISK_SHARING, root)
    }

    pub fn clears_up(root: &Path) -> Self {
        Self::new(CLEARING_UP, root)
    }
}

pub fn shares_disk_space(root: &Path, audit: Arc<dyn AwayAudit>) -> Arc<GatewayChoice> {
    let saved = Arc::new(FileChoice::shares_disk_space(root));
    Arc::new(GatewayChoice::shares_disk_space(saved, audit))
}

pub fn clears_up(root: &Path, audit: Arc<dyn AwayAudit>) -> Arc<GatewayChoice> {
    let saved = Arc::new(FileChoice::clears_up(root));
    Arc::new(GatewayChoice::clears_up(saved, audit))
}

impl SavedChoice for FileChoice {
    fn read(&self) -> Result<Option<bool>, AwayError> {
        let kept: Option<StoredChoice> = self.settings.read(self.name)?;
        Ok(kept.map(|kept| kept.is_on))
    }

    fn save(&self, is_on: bool) -> Result<(), AwayError> {
        self.settings.save(self.name, &StoredChoice { is_on })
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct StoredServerCopy {
    project: PathBuf,
    source: String,
    host: String,
    port: String,
    name: String,
}

pub struct FileServerCopyList {
    chats: SavedFiles,
}

impl FileServerCopyList {
    pub fn new(root: PathBuf) -> Self {
        Self {
            chats: SavedFiles::new(root),
        }
    }
}

pub fn server_copies(
    servers: Arc<dyn ServerDatabases>,
    root: &Path,
    audit: Arc<dyn AwayAudit>,
) -> Arc<ServerCopies> {
    let list = FileServerCopyList::new(root.join("server-databases"));
    Arc::new(ServerCopies::new(servers, Arc::new(list), audit))
}

impl ServerCopyList for FileServerCopyList {
    fn all(&self) -> Result<(Vec<Vec<ServerCopy>>, Vec<String>), AwayError> {
        self.chats.all(|chat| self.read(chat).map(Some))
    }

    fn read(&self, chat: &str) -> Result<Vec<ServerCopy>, AwayError> {
        let stored: Option<Vec<StoredServerCopy>> = self.chats.read(chat)?;
        let copies = stored.into_iter().flatten().map(|one| ServerCopy {
            chat: chat.to_owned(),
            project: one.project,
            source: one.source,
            host: one.host,
            port: one.port,
            name: one.name,
        });
        Ok(copies.collect())
    }

    fn save(&self, chat: &str, copies: &[ServerCopy]) -> Result<(), AwayError> {
        if copies.is_empty() {
            return self.chats.remove(chat);
        }
        let stored = copies.iter().cloned().map(|one| StoredServerCopy {
            project: one.project,
            source: one.source,
            host: one.host,
            port: one.port,
            name: one.name,
        });
        self.chats.save(chat, &stored.collect::<Vec<_>>())
    }
}
