mod chats;
mod databases;
mod setup;

pub use crate::LentKey;
pub(crate) use chats::ENDED;
pub use chats::{
    ApprovalMode, Between, BoxProject, CameBack, ChatCard, ChatRecord, ChatRoot, ChatRuns, Giver,
    HandedChat, ReceivedChat, Seat, Theirs, Wish,
};
pub use databases::{OwnDatabase, OwnDatabases, ServerCopy, SetBack, WhyMissing};
use nessa_away_core::{Away, Machine, Site};
pub use setup::{
    can_be_commands, cause_of, commands_for, files_that_say, Setup, SetupAnswer, SetupCause,
    SetupFailure, SetupStands, LONGEST_COMMAND, MOST_COMMANDS,
};
use std::{borrow::Cow, fmt, path::PathBuf};

const MOST_NOTICES: usize = 20;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AwayEvent {
    pub at_ms: u64,
    pub thread: String,
    pub machine: String,
    pub action: Cow<'static, str>,
    pub before: String,
    pub after: String,
    pub cause: String,
    pub failure: Option<Cow<'static, str>>,
    pub initiator: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AwayMachine {
    pub id: String,
    pub made: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FarSession {
    pub conversation: String,
    pub open: bool,
    pub model: String,
    pub mode: String,
    pub key: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AwayRecord {
    pub thread: String,
    pub project: PathBuf,
    pub within: PathBuf,
    pub branch: String,
    pub folder: PathBuf,
    pub made_by: String,
    pub made_at_ms: u64,
    pub used_at_ms: u64,
    pub away: Away,
    pub machine: AwayMachine,
    pub far: Option<FarSession>,
    pub far_folder: u32,
    pub arrived: u32,
    pub notices: Vec<String>,
    pub running: Option<String>,
    pub spoken_in: Option<String>,
    pub trouble: Option<String>,
    pub failures: u32,
    pub waits_until_ms: u64,
    pub site: Site,
}

impl AwayRecord {
    pub fn counts(&self) -> bool {
        self.site.is_kept() && self.away.machine() == Machine::Held
    }

    pub fn starts_over(&self, conversation: &str) -> bool {
        let last = self.spoken_in.as_deref();
        last.is_some_and(|last| last != conversation)
    }

    pub fn is_unused(&self) -> bool {
        self.away.trips() == 0 && !self.machine.made
    }

    pub fn move_key(&self) -> String {
        format!("{}-{}", self.thread, self.away.trips())
    }

    pub fn will_say(&mut self, told: Vec<String>) {
        for told in told {
            if !self.notices.contains(&told) {
                self.notices.push(told);
            }
        }
        let over = self.notices.len().saturating_sub(MOST_NOTICES);
        self.notices.drain(..over);
    }

    pub fn arrived_by(&self) -> String {
        format!("{}-{}", self.thread, self.arrived)
    }

    pub fn far_root(&self) -> String {
        match self.far_folder {
            0 => format!("nessa-threads/{}", self.thread),
            next => format!("nessa-threads/{}-{next}", self.thread),
        }
    }

    pub fn placed(&self) -> Result<Placed, AwayError> {
        if self.site != Site::Ready {
            return Err(AwayError::TakenBack);
        }
        Ok(Placed {
            machine: match self.away.machine() {
                Machine::Theirs => self.machine.id.clone(),
                Machine::NotHeld | Machine::Held => "new".into(),
            },
            branch: self.branch.clone(),
            folder: self.folder.join(&self.within),
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Placed {
    pub machine: String,
    pub branch: String,
    pub folder: PathBuf,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OwnCopy {
    pub chat: String,
    pub project: PathBuf,
    pub begun_in: Option<PathBuf>,
    pub within: PathBuf,
    pub from: String,
    pub branch: String,
    pub folder: PathBuf,
    pub made_by: String,
    pub is_made: bool,
    pub steps: Vec<WorkStep>,
    pub taken_in: Option<TakenIn>,
    pub databases: Option<OwnDatabases>,
    pub quiet_since_ms: Option<u64>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TakenIn {
    pub commit: String,
    pub work: String,
    pub target: String,
    pub marked: Vec<String>,
    pub bare: Vec<String>,
    pub who: String,
    pub asked_in: String,
    pub presses: u32,
    pub needs_press: bool,
}

impl TakenIn {
    pub fn turn(&self) -> String {
        format!("combine-{}-{}", self.commit, self.presses)
    }

    pub fn files(&self) -> Vec<String> {
        self.marked.iter().chain(&self.bare).cloned().collect()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SavedWork {
    pub head: String,
    pub branch: Option<String>,
    pub commit: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RemovedStep {
    Clears,
    Builds,
    ComesBack,
    IsClear,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RemovedCopy {
    pub copy: OwnCopy,
    pub saved: SavedWork,
    pub at_ms: u64,
    pub step: RemovedStep,
}

const MOST_STEPS: usize = 20;

impl OwnCopy {
    pub fn writes_down(&mut self, step: WorkStep) {
        self.steps.push(step);
        if self.steps.len() > MOST_STEPS {
            let unlanded = self
                .steps
                .iter()
                .position(|step| step.state == StepState::Written);
            let last = self.steps.len() - 1;
            self.steps
                .remove(unlanded.filter(|at| *at < last).unwrap_or(0));
        }
    }

    pub fn marks(&mut self, after: &str, state: StepState) {
        for step in self.steps.iter_mut().filter(|step| step.after == after) {
            step.state = state;
        }
        self.steps
            .retain(|step| step.kind.is_onto_the_target() || step.state != StepState::Noted);
    }

    pub fn branch_of(&self, kind: StepKind) -> &str {
        match kind {
            StepKind::Save | StepKind::TakeIn => &self.branch,
            StepKind::Add | StepKind::Undo => &self.from,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StepState {
    Written,
    Landed,
    Noted,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StepKind {
    Save,
    TakeIn,
    Add,
    Undo,
}

impl StepKind {
    pub fn is_onto_the_target(self) -> bool {
        match self {
            Self::Save | Self::TakeIn => false,
            Self::Add | Self::Undo => true,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorkStep {
    pub kind: StepKind,
    pub before: String,
    pub after: String,
    pub who: String,
    pub by_itself: bool,
    pub state: StepState,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KnownMachine {
    pub id: String,
    pub name: String,
}

fn short(id: &str) -> String {
    id.chars()
        .filter(char::is_ascii_alphanumeric)
        .take(8)
        .collect()
}

pub fn branch_of(thread: &str) -> String {
    format!("nessa/{}", short(thread))
}

pub fn own_branch_of(chat: &str, about: Option<&str>) -> String {
    match about {
        Some(words) => format!("nessa/{words}-{}", short(chat)),
        None => format!("nessa/chat-{chat}"),
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AwayError {
    UnknownPlace(Vec<KnownMachine>),
    NoProject,
    NotGit,
    NoCommit,
    NoCloud(String),
    TooMany(usize),
    NotPlaced,
    TakenBack,
    MachineGone,
    NoSignIn(String),
    Machine(String),
    Lost(String),
    Files(String),
    NoSession,
    AtWork,
    Stays(String),
    History(String),
    Refused(String),
    Unreadable(String),
    Git(String),
    Record(String),
    Unrecorded(String),
    TurnFailed(String),
    Cloud(String),
    Parcel(String),
}

impl AwayError {
    pub fn with_words(self, change: impl FnOnce(String) -> String) -> Self {
        match self {
            Self::NoCloud(why) => Self::NoCloud(change(why)),
            Self::NoSignIn(why) => Self::NoSignIn(change(why)),
            Self::Machine(why) => Self::Machine(change(why)),
            Self::Lost(why) => Self::Lost(change(why)),
            Self::Files(why) => Self::Files(change(why)),
            Self::Stays(why) => Self::Stays(change(why)),
            Self::History(why) => Self::History(change(why)),
            Self::Refused(why) => Self::Refused(change(why)),
            Self::Unreadable(why) => Self::Unreadable(change(why)),
            Self::Git(why) => Self::Git(change(why)),
            Self::Record(why) => Self::Record(change(why)),
            Self::Unrecorded(why) => Self::Unrecorded(change(why)),
            Self::TurnFailed(why) => Self::TurnFailed(change(why)),
            Self::Cloud(why) => Self::Cloud(change(why)),
            Self::Parcel(why) => Self::Parcel(change(why)),
            error @ (Self::UnknownPlace(_)
            | Self::NoProject
            | Self::NotGit
            | Self::NoCommit
            | Self::TooMany(_)
            | Self::NotPlaced
            | Self::TakenBack
            | Self::MachineGone
            | Self::NoSession
            | Self::AtWork) => error,
        }
    }

    pub fn word(&self) -> &'static str {
        match self {
            Self::UnknownPlace(_) => "unknown_place",
            Self::NoProject => "no_project",
            Self::NotGit => "not_git",
            Self::NoCommit => "no_commit",
            Self::NoCloud(_) => "no_cloud",
            Self::TooMany(_) => "too_many",
            Self::NotPlaced => "not_placed",
            Self::TakenBack => "taken_back",
            Self::MachineGone => "machine_gone",
            Self::NoSignIn(_) => "no_sign_in",
            Self::Machine(_) => "machine",
            Self::Lost(_) => "lost",
            Self::Files(_) => "files",
            Self::NoSession => "no_session",
            Self::AtWork => "at_work",
            Self::Stays(_) => "stays",
            Self::History(_) => "history",
            Self::Refused(_) => "refused",
            Self::Unreadable(_) => "unreadable",
            Self::Git(_) => "git",
            Self::Record(_) => "record",
            Self::Unrecorded(_) => "unrecorded",
            Self::TurnFailed(_) => "turn_failed",
            Self::Cloud(_) => "cloud",
            Self::Parcel(_) => "parcel",
        }
    }
}

impl fmt::Display for AwayError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownPlace(known) if known.is_empty() => f.write_str(
                "Nessa knows no machine with that id. There is \"here\", and \"new\" for a machine of its own.",
            ),
            Self::UnknownPlace(known) => {
                f.write_str(
                    "Nessa knows no machine with that id. There is \"here\", \"new\" for a machine of its own, and:",
                )?;
                for each in known {
                    write!(f, " {} ({})", each.id, each.name)?;
                }
                Ok(())
            }
            Self::NoProject => f.write_str(
                "a thread on another machine needs a project with a folder, since its files go along",
            ),
            Self::NotGit => f.write_str(
                "the project's folder isn't a git repository, and only those can go to another machine",
            ),
            Self::NoCommit => f.write_str("the project's repository has no commit yet"),
            Self::NoCloud(why) => write!(f, "no cloud can make a machine now: {why}"),
            Self::TooMany(most) => write!(
                f,
                "there are {most} machines for threads already, which is the maximum (subagents.maxMachines). Close a thread that is done and try again"
            ),
            Self::NotPlaced => f.write_str("this thread has no place on another machine"),
            Self::TakenBack => f.write_str(
                "the place of this thread was taken back before the thread was made. Close it and start a new one",
            ),
            Self::MachineGone => f.write_str("the machine of this thread was deleted"),
            Self::NoSignIn(why) | Self::Stays(why) => f.write_str(why),
            Self::Machine(why) => write!(f, "the machine isn't ready: {why}"),
            Self::Lost(why) => write!(f, "the connection to the machine was lost: {why}"),
            Self::Files(why) => write!(f, "the files couldn't be moved: {why}"),
            Self::NoSession => f.write_str("the session on the other machine is gone"),
            Self::AtWork => f.write_str(
                "this chat is at work. Stop it or wait until it is done, then move it",
            ),
            Self::History(why) => write!(f, "the chat's history couldn't be moved: {why}"),
            Self::Refused(why) => write!(f, "the machine refused: {why}"),
            Self::Unreadable(why) => write!(f, "the machine's answer can't be read: {why}"),
            Self::Git(why) => write!(f, "git failed: {why}"),
            Self::Record(why) => write!(f, "the thread's record can't be used: {why}"),
            Self::Unrecorded(why) => write!(f, "the step couldn't be recorded: {why}"),
            Self::TurnFailed(why) => f.write_str(why),
            Self::Cloud(why) => write!(f, "Nessa Cloud can't do this now: {why}"),
            Self::Parcel(why) => write!(f, "what was sent can't be opened: {why}"),
        }
    }
}

impl std::error::Error for AwayError {}
