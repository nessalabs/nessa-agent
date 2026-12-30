use crate::shapes::{
    ArtifactLibrarySort, ArtifactReach, GithubConnectEnd, GithubConnectState, IssueGithubRefresh,
    IssueIntent, IssuePriority, IssueSlotName, IssueStatus, McpAuthorizationPhase,
    McpRemoteObservation, McpServerKind, McpServerProblemCode, McpServersInspectCut,
    PluginCatalogueTrust, PluginDesktopRequest, PluginRight, PluginServerRuntime, PluginTrust,
    PluginViewOpens, PluginViewPlace, ProviderCloseOutcome, ProviderReviewLifecycle,
    ProviderReviewSide, WorkflowMissing, WorkflowProblem, WorkflowRunStanding, WorkflowScheduleOff,
    WorkflowStepFailure, WorkflowStepKind, WorkflowStepStanding, WorkflowWay,
};

impl ArtifactReach {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Own => "own",
            Self::Group => "group",
            Self::Share => "share",
        }
    }
}
impl ArtifactLibrarySort {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Newest => "newest",
            Self::Recent => "recent",
        }
    }
}
impl McpServerKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Stdio => "stdio",
            Self::Remote => "remote",
        }
    }
}
impl McpAuthorizationPhase {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Unauthenticated => "unauthenticated",
            Self::ConsentNeeded => "consent_needed",
            Self::PendingConsent => "pending_consent",
            Self::Ready => "ready",
            Self::ScopeRequired => "scope_required",
            Self::AuthorizationIncomplete => "authorization_incomplete",
            Self::Revoking => "revoking",
            Self::RevocationIncomplete => "revocation_incomplete",
        }
    }
}
impl McpRemoteObservation {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Acknowledged => "acknowledged",
            Self::Unsupported => "unsupported",
            Self::Unconfirmed => "unconfirmed",
        }
    }
}
impl PluginViewPlace {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Sidebar => "sidebar",
            Self::Pane => "pane",
            Self::NewTab => "newTab",
            Self::Focus => "focus",
        }
    }
}
impl PluginViewOpens {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Here => "here",
            Self::Beside => "beside",
        }
    }
}
impl PluginTrust {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Nessa => "nessa",
            Self::Team => "team",
            Self::Local => "local",
            Self::Blocked => "blocked",
        }
    }
}
impl PluginDesktopRequest {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::LocalCode => "localCode",
            Self::Notifications => "notifications",
            Self::Tray => "tray",
        }
    }
}
impl PluginServerRuntime {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Node => "node",
            Self::Bun => "bun",
        }
    }
}
impl PluginRight {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::SessionsRead => "sessions.read",
            Self::SessionsChange => "sessions.change",
            Self::SessionsReadEverywhere => "sessions.read.everywhere",
            Self::SessionsChangeEverywhere => "sessions.change.everywhere",
            Self::IssuesRead => "issues.read",
            Self::IssuesChange => "issues.change",
            Self::IssuesReadEverywhere => "issues.read.everywhere",
            Self::IssuesChangeEverywhere => "issues.change.everywhere",
            Self::ArtifactsRead => "artifacts.read",
            Self::ArtifactsChange => "artifacts.change",
            Self::ArtifactsReadEverywhere => "artifacts.read.everywhere",
            Self::ArtifactsChangeEverywhere => "artifacts.change.everywhere",
            Self::RecordsRead => "records.read",
            Self::RecordsChange => "records.change",
            Self::WindowChange => "window.change",
            Self::WindowReadEverywhere => "window.read.everywhere",
            Self::WindowChangeEverywhere => "window.change.everywhere",
            Self::MachinesReadEverywhere => "machines.read.everywhere",
            Self::MachinesChangeEverywhere => "machines.change.everywhere",
            Self::TerminalsReadEverywhere => "terminals.read.everywhere",
            Self::TerminalsChangeEverywhere => "terminals.change.everywhere",
            Self::SharingRead => "sharing.read",
            Self::SharingChange => "sharing.change",
            Self::SharingReadEverywhere => "sharing.read.everywhere",
            Self::SharingChangeEverywhere => "sharing.change.everywhere",
            Self::VoiceReadEverywhere => "voice.read.everywhere",
            Self::VoiceChangeEverywhere => "voice.change.everywhere",
            Self::UsageReadEverywhere => "usage.read.everywhere",
            Self::UsageChangeEverywhere => "usage.change.everywhere",
            Self::AgentsRead => "agents.read",
            Self::AgentsChangeEverywhere => "agents.change.everywhere",
            Self::ProjectsRead => "projects.read",
            Self::ProjectsChange => "projects.change",
            Self::ProjectsReadEverywhere => "projects.read.everywhere",
            Self::ProjectsChangeEverywhere => "projects.change.everywhere",
            Self::ComputeReadEverywhere => "compute.read.everywhere",
            Self::ComputeChangeEverywhere => "compute.change.everywhere",
            Self::SimulatorsReadEverywhere => "simulators.read.everywhere",
            Self::SimulatorsChangeEverywhere => "simulators.change.everywhere",
            Self::WorkflowsReadEverywhere => "workflows.read.everywhere",
            Self::WorkflowsChangeEverywhere => "workflows.change.everywhere",
            Self::Everything => "everything",
        }
    }
}
impl PluginCatalogueTrust {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Nessa => "nessa",
            Self::Team => "team",
        }
    }
}
impl McpServerProblemCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::TooMany => "too_many",
            Self::DuplicateName => "duplicate_name",
            Self::Name => "name",
            Self::Command => "command",
            Self::Arguments => "arguments",
            Self::EnvironmentName => "environment_name",
            Self::ReservedEnvironmentName => "reserved_environment_name",
            Self::EnvironmentValue => "environment_value",
            Self::EnvironmentValueMissing => "environment_value_missing",
            Self::EnvironmentNameRepeated => "environment_name_repeated",
            Self::Url => "url",
            Self::DuplicateServerId => "duplicate_server_id",
        }
    }
}
impl McpServersInspectCut {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Tools => "tools",
            Self::Ui => "ui",
            Self::Bytes => "bytes",
            Self::Stopping => "stopping",
        }
    }
}
impl ProviderCloseOutcome {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Applied => "applied",
            Self::Conflict => "conflict",
            Self::Unknown => "unknown",
            Self::Unapplied => "unapplied",
        }
    }
}
impl GithubConnectState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::SignedOut => "signed_out",
            Self::Connecting => "connecting",
            Self::Connected => "connected",
        }
    }
}
impl GithubConnectEnd {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Expired => "expired",
            Self::Denied => "denied",
            Self::Cancelled => "cancelled",
            Self::Rejected => "rejected",
            Self::Unreachable => "unreachable",
            Self::StoreUnavailable => "store_unavailable",
            Self::AuditUnavailable => "audit_unavailable",
        }
    }
}
impl IssueStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Backlog => "backlog",
            Self::Todo => "todo",
            Self::Working => "working",
            Self::Review => "review",
            Self::Done => "done",
            Self::Canceled => "canceled",
        }
    }
}
impl IssuePriority {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Urgent => "urgent",
            Self::High => "high",
            Self::Medium => "medium",
            Self::Low => "low",
        }
    }
}
impl IssueIntent {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Note => "note",
            Self::Plan => "plan",
            Self::Update => "update",
            Self::Question => "question",
            Self::Review => "review",
            Self::Done => "done",
        }
    }
}
impl ProviderReviewLifecycle {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Draft => "draft",
            Self::Open => "open",
            Self::Closed => "closed",
            Self::Merged => "merged",
            Self::Unavailable => "unavailable",
        }
    }
}
impl ProviderReviewSide {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Before => "before",
            Self::After => "after",
        }
    }
}
impl IssueSlotName {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::IssueDetails => "issue.details",
        }
    }
}
impl IssueGithubRefresh {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Cached => "cached",
            Self::Now => "now",
        }
    }
}
impl WorkflowStepKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Start => "start",
            Self::Script => "script",
            Self::Agent => "agent",
            Self::If => "if",
            Self::Ask => "ask",
            Self::Stop => "stop",
        }
    }
}
impl WorkflowWay {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Yes => "yes",
            Self::No => "no",
        }
    }
}
impl WorkflowScheduleOff {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::NotAllowed => "not_allowed",
            Self::Unfinished => "unfinished",
            Self::Failing => "failing",
            Self::DailyLimit => "daily_limit",
        }
    }
}
impl WorkflowMissing {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::NothingAfterStart => "nothing_after_start",
            Self::NothingLeadsHere => "nothing_leads_here",
            Self::NoScript => "no_script",
            Self::NoWords => "no_words",
            Self::YesLeadsNowhere => "yes_leads_nowhere",
            Self::NoLeadsNowhere => "no_leads_nowhere",
        }
    }
}
impl WorkflowRunStanding {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Running => "running",
            Self::Stopping => "stopping",
            Self::Done => "done",
            Self::Failed => "failed",
            Self::Stopped => "stopped",
        }
    }
}
impl WorkflowStepStanding {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Next => "next",
            Self::Now => "now",
            Self::Asking => "asking",
            Self::Done => "done",
            Self::PassedBy => "passed_by",
            Self::Failed => "failed",
            Self::CutOff => "cut_off",
        }
    }
}
impl WorkflowStepFailure {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::ScriptThrew => "script_threw",
            Self::ScriptTooSlow => "script_too_slow",
            Self::ScriptTooBig => "script_too_big",
            Self::NotJson => "not_json",
            Self::NotYesOrNo => "not_yes_or_no",
            Self::GaveTooMuch => "gave_too_much",
            Self::ScriptsUnavailable => "scripts_unavailable",
            Self::AgentUnavailable => "agent_unavailable",
            Self::AgentFailed => "agent_failed",
            Self::Broken => "broken",
        }
    }
}
impl WorkflowProblem {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::TooLarge => "too_large",
            Self::NameLength => "name_length",
            Self::TooManySteps => "too_many_steps",
            Self::TooManyLinks => "too_many_links",
            Self::StepId => "step_id",
            Self::StepParts => "step_parts",
            Self::StepNameLength => "step_name_length",
            Self::WordsTooLong => "words_too_long",
            Self::ScriptTooLong => "script_too_long",
            Self::RepeatedStep => "repeated_step",
            Self::NotOneStart => "not_one_start",
            Self::LinkToNowhere => "link_to_nowhere",
            Self::RepeatedLink => "repeated_link",
            Self::WrongWay => "wrong_way",
            Self::LeadsToStart => "leads_to_start",
            Self::GoesOnAfterStop => "goes_on_after_stop",
            Self::Circle => "circle",
            Self::NotATime => "not_a_time",
            Self::TooOften => "too_often",
        }
    }
}
impl From<nessa_types::app_rights::PluginRight> for PluginRight {
    fn from(right: nessa_types::app_rights::PluginRight) -> Self {
        match right {
            nessa_types::app_rights::PluginRight::SessionsRead => Self::SessionsRead,
            nessa_types::app_rights::PluginRight::SessionsChange => Self::SessionsChange,
            nessa_types::app_rights::PluginRight::SessionsReadEverywhere => {
                Self::SessionsReadEverywhere
            }
            nessa_types::app_rights::PluginRight::SessionsChangeEverywhere => {
                Self::SessionsChangeEverywhere
            }
            nessa_types::app_rights::PluginRight::IssuesRead => Self::IssuesRead,
            nessa_types::app_rights::PluginRight::IssuesChange => Self::IssuesChange,
            nessa_types::app_rights::PluginRight::IssuesReadEverywhere => {
                Self::IssuesReadEverywhere
            }
            nessa_types::app_rights::PluginRight::IssuesChangeEverywhere => {
                Self::IssuesChangeEverywhere
            }
            nessa_types::app_rights::PluginRight::ArtifactsRead => Self::ArtifactsRead,
            nessa_types::app_rights::PluginRight::ArtifactsChange => Self::ArtifactsChange,
            nessa_types::app_rights::PluginRight::ArtifactsReadEverywhere => {
                Self::ArtifactsReadEverywhere
            }
            nessa_types::app_rights::PluginRight::ArtifactsChangeEverywhere => {
                Self::ArtifactsChangeEverywhere
            }
            nessa_types::app_rights::PluginRight::RecordsRead => Self::RecordsRead,
            nessa_types::app_rights::PluginRight::RecordsChange => Self::RecordsChange,
            nessa_types::app_rights::PluginRight::WindowChange => Self::WindowChange,
            nessa_types::app_rights::PluginRight::WindowReadEverywhere => {
                Self::WindowReadEverywhere
            }
            nessa_types::app_rights::PluginRight::WindowChangeEverywhere => {
                Self::WindowChangeEverywhere
            }
            nessa_types::app_rights::PluginRight::MachinesReadEverywhere => {
                Self::MachinesReadEverywhere
            }
            nessa_types::app_rights::PluginRight::MachinesChangeEverywhere => {
                Self::MachinesChangeEverywhere
            }
            nessa_types::app_rights::PluginRight::TerminalsReadEverywhere => {
                Self::TerminalsReadEverywhere
            }
            nessa_types::app_rights::PluginRight::TerminalsChangeEverywhere => {
                Self::TerminalsChangeEverywhere
            }
            nessa_types::app_rights::PluginRight::SharingRead => Self::SharingRead,
            nessa_types::app_rights::PluginRight::SharingChange => Self::SharingChange,
            nessa_types::app_rights::PluginRight::SharingReadEverywhere => {
                Self::SharingReadEverywhere
            }
            nessa_types::app_rights::PluginRight::SharingChangeEverywhere => {
                Self::SharingChangeEverywhere
            }
            nessa_types::app_rights::PluginRight::VoiceReadEverywhere => Self::VoiceReadEverywhere,
            nessa_types::app_rights::PluginRight::VoiceChangeEverywhere => {
                Self::VoiceChangeEverywhere
            }
            nessa_types::app_rights::PluginRight::UsageReadEverywhere => Self::UsageReadEverywhere,
            nessa_types::app_rights::PluginRight::UsageChangeEverywhere => {
                Self::UsageChangeEverywhere
            }
            nessa_types::app_rights::PluginRight::AgentsRead => Self::AgentsRead,
            nessa_types::app_rights::PluginRight::AgentsChangeEverywhere => {
                Self::AgentsChangeEverywhere
            }
            nessa_types::app_rights::PluginRight::ProjectsRead => Self::ProjectsRead,
            nessa_types::app_rights::PluginRight::ProjectsChange => Self::ProjectsChange,
            nessa_types::app_rights::PluginRight::ProjectsReadEverywhere => {
                Self::ProjectsReadEverywhere
            }
            nessa_types::app_rights::PluginRight::ProjectsChangeEverywhere => {
                Self::ProjectsChangeEverywhere
            }
            nessa_types::app_rights::PluginRight::ComputeReadEverywhere => {
                Self::ComputeReadEverywhere
            }
            nessa_types::app_rights::PluginRight::ComputeChangeEverywhere => {
                Self::ComputeChangeEverywhere
            }
            nessa_types::app_rights::PluginRight::SimulatorsReadEverywhere => {
                Self::SimulatorsReadEverywhere
            }
            nessa_types::app_rights::PluginRight::SimulatorsChangeEverywhere => {
                Self::SimulatorsChangeEverywhere
            }
            nessa_types::app_rights::PluginRight::WorkflowsReadEverywhere => {
                Self::WorkflowsReadEverywhere
            }
            nessa_types::app_rights::PluginRight::WorkflowsChangeEverywhere => {
                Self::WorkflowsChangeEverywhere
            }
            nessa_types::app_rights::PluginRight::Everything => Self::Everything,
        }
    }
}
impl From<PluginRight> for nessa_types::app_rights::PluginRight {
    fn from(right: PluginRight) -> Self {
        match right {
            PluginRight::SessionsRead => Self::SessionsRead,
            PluginRight::SessionsChange => Self::SessionsChange,
            PluginRight::SessionsReadEverywhere => Self::SessionsReadEverywhere,
            PluginRight::SessionsChangeEverywhere => Self::SessionsChangeEverywhere,
            PluginRight::IssuesRead => Self::IssuesRead,
            PluginRight::IssuesChange => Self::IssuesChange,
            PluginRight::IssuesReadEverywhere => Self::IssuesReadEverywhere,
            PluginRight::IssuesChangeEverywhere => Self::IssuesChangeEverywhere,
            PluginRight::ArtifactsRead => Self::ArtifactsRead,
            PluginRight::ArtifactsChange => Self::ArtifactsChange,
            PluginRight::ArtifactsReadEverywhere => Self::ArtifactsReadEverywhere,
            PluginRight::ArtifactsChangeEverywhere => Self::ArtifactsChangeEverywhere,
            PluginRight::RecordsRead => Self::RecordsRead,
            PluginRight::RecordsChange => Self::RecordsChange,
            PluginRight::WindowChange => Self::WindowChange,
            PluginRight::WindowReadEverywhere => Self::WindowReadEverywhere,
            PluginRight::WindowChangeEverywhere => Self::WindowChangeEverywhere,
            PluginRight::MachinesReadEverywhere => Self::MachinesReadEverywhere,
            PluginRight::MachinesChangeEverywhere => Self::MachinesChangeEverywhere,
            PluginRight::TerminalsReadEverywhere => Self::TerminalsReadEverywhere,
            PluginRight::TerminalsChangeEverywhere => Self::TerminalsChangeEverywhere,
            PluginRight::SharingRead => Self::SharingRead,
            PluginRight::SharingChange => Self::SharingChange,
            PluginRight::SharingReadEverywhere => Self::SharingReadEverywhere,
            PluginRight::SharingChangeEverywhere => Self::SharingChangeEverywhere,
            PluginRight::VoiceReadEverywhere => Self::VoiceReadEverywhere,
            PluginRight::VoiceChangeEverywhere => Self::VoiceChangeEverywhere,
            PluginRight::UsageReadEverywhere => Self::UsageReadEverywhere,
            PluginRight::UsageChangeEverywhere => Self::UsageChangeEverywhere,
            PluginRight::AgentsRead => Self::AgentsRead,
            PluginRight::AgentsChangeEverywhere => Self::AgentsChangeEverywhere,
            PluginRight::ProjectsRead => Self::ProjectsRead,
            PluginRight::ProjectsChange => Self::ProjectsChange,
            PluginRight::ProjectsReadEverywhere => Self::ProjectsReadEverywhere,
            PluginRight::ProjectsChangeEverywhere => Self::ProjectsChangeEverywhere,
            PluginRight::ComputeReadEverywhere => Self::ComputeReadEverywhere,
            PluginRight::ComputeChangeEverywhere => Self::ComputeChangeEverywhere,
            PluginRight::SimulatorsReadEverywhere => Self::SimulatorsReadEverywhere,
            PluginRight::SimulatorsChangeEverywhere => Self::SimulatorsChangeEverywhere,
            PluginRight::WorkflowsReadEverywhere => Self::WorkflowsReadEverywhere,
            PluginRight::WorkflowsChangeEverywhere => Self::WorkflowsChangeEverywhere,
            PluginRight::Everything => Self::Everything,
        }
    }
}
