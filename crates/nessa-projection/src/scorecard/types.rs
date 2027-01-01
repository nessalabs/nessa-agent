use nessa_conversation_core::scorecard::SteerKind;
pub use nessa_trace_core::steers::SteerOriginKind;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScorecardExternalWait {
    pub execution_id: String,
    pub tool_name: String,
    pub requested_at_ms: u64,
    pub ended_at_ms: Option<u64>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ScorecardStanding {
    Working,
    Stopped,
    Ready {
        is_pushed: Option<bool>,
        still_failing: Option<String>,
    },
    NeedsOk {
        tool: String,
    },
    NeedsAnswer {
        question: String,
    },
    Stuck {
        failed_times: u32,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScorecardTestsState {
    Passed,
    Failing,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ScorecardTestsStand {
    Ran {
        state: ScorecardTestsState,
        command: String,
    },
    NotRun,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScorecardChanges {
    pub additions: u64,
    pub deletions: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScorecardRulesSummary {
    pub corrected: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScorecardLongestWait {
    pub ms: u64,
    pub on: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScorecardTimeSpent {
    pub total_ms: u64,
    pub waited_on_you_ms: u64,
    pub longest_wait: Option<ScorecardLongestWait>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScorecardOverview {
    pub standing: ScorecardStanding,
    pub tests: Option<ScorecardTestsStand>,
    pub changes: Option<ScorecardChanges>,
    pub rules: Option<ScorecardRulesSummary>,
    pub steers: Option<u64>,
    pub tool_calls: Option<u64>,
    pub cost_micros: Option<u64>,
    pub time: Option<ScorecardTimeSpent>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScorecardSpot {
    pub turn_id: String,
    pub tool_call_id: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ScorecardToolGroupKind {
    Command,
    Edit,
    Read,
    Search,
    Other,
}

impl ScorecardToolGroupKind {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Command => "command",
            Self::Edit => "edit",
            Self::Read => "read",
            Self::Search => "search",
            Self::Other => "other",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScorecardToolFailure {
    ExitCode,
    TimedOut,
    RefusedByRule,
    Connection,
    AgentError,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScorecardToolNotRunBy {
    You,
    Stop,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ScorecardToolRunEnd {
    Waiting,
    Running,
    Completed { ms: Option<u64> },
    Failed { why: Option<ScorecardToolFailure> },
    NotRun { by: ScorecardToolNotRunBy },
}

impl ScorecardToolRunEnd {
    pub const fn is_finished(&self) -> bool {
        matches!(self, Self::Completed { .. } | Self::Failed { .. })
    }

    pub const fn is_failed(&self) -> bool {
        matches!(self, Self::Failed { .. })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScorecardToolRun {
    pub id: String,
    pub turn: u32,
    pub turn_text: String,
    pub spot: ScorecardSpot,
    pub end: ScorecardToolRunEnd,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScorecardToolGroup {
    pub key: String,
    pub kind: ScorecardToolGroupKind,
    pub target: String,
    pub runs: u32,
    pub failures: u32,
    pub is_failing: bool,
    pub latest: ScorecardToolRun,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScorecardToolSectionId {
    Failing,
    Failed,
    Command,
    Edit,
    Look,
    Other,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScorecardMore {
    pub left: u32,
    pub cursor: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScorecardPart<T> {
    pub items: Vec<T>,
    pub more: Option<ScorecardMore>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScorecardToolSection {
    pub id: ScorecardToolSectionId,
    pub count: u32,
    pub groups: ScorecardPart<ScorecardToolGroup>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScorecardToolShow {
    Everything,
    Look,
    Edit,
    Command,
    Failed,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScorecardToolAsk {
    pub find: String,
    pub show: ScorecardToolShow,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ScorecardRuleState {
    Corrected,
    Followed,
    NotUsed,
    Told,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScorecardRuleUse {
    pub id: String,
    pub turn: u32,
    pub note: String,
    pub spot: ScorecardSpot,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScorecardRule {
    pub id: String,
    pub rev: u64,
    pub text: String,
    pub state: ScorecardRuleState,
    pub uses: Vec<ScorecardRuleUse>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScorecardSteerOrigin {
    pub kind: SteerOriginKind,
    pub detail: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScorecardSteer {
    pub id: String,
    pub kind: SteerKind,
    pub origin: ScorecardSteerOrigin,
    pub words: Option<String>,
    pub at_ms: u64,
    pub sent_at_ms: Option<u64>,
    pub chat_title: String,
    pub before: String,
    pub target: Option<String>,
    pub after: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScorecardSteerPlace {
    Chat,
    Project,
    Everywhere,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScorecardSteerAsk {
    pub place: ScorecardSteerPlace,
    pub kind: Option<SteerKind>,
    pub days: Option<u32>,
    pub is_unsent_only: bool,
    pub origin: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScorecardSteerSend {
    pub request_id: String,
    pub steer_ids: Vec<String>,
    pub prompt: String,
    pub agent_id: String,
    pub place: ScorecardSteerPlace,
}
