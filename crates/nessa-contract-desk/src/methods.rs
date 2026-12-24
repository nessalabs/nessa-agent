#![allow(clippy::enum_variant_names)]
use nessa_product_values::{ErrorCode, Method, NoParams, ProductLane, TimeLimit, UnlistedCode};
use serde_json::{json, Value};

use crate::shapes;

pub mod names {
    pub const SESSION_AUTHENTICATE: &str = "session.authenticate";
    pub const AUTH_SESSION: &str = "auth.session";
    pub const SESSION_REFRESH: &str = "session.refresh";
    pub const SERVER_HEALTH: &str = "server.health";
    pub const SERVER_REACH: &str = "server.reach";
    pub const SERVER_ACTIVITY: &str = "server.activity";
    pub const SERVER_DRAIN: &str = "server.drain";
    pub const SERVER_REOPEN: &str = "server.reopen";
    pub const TAB_OPEN: &str = "tab.open";
    pub const REFERENCE_OPEN: &str = "reference.open";
    pub const FOLLOWS_STOP: &str = "follows.stop";
    pub const CONVERSATION_SET_USAGE_LIMIT_AUTO_CONTINUE: &str =
        "conversation.setUsageLimitAutoContinue";
    pub const WORKSPACE_PUBLISH: &str = "workspace.publish";
    pub const WORKSPACE_ANSWER: &str = "workspace.answer";
    pub const WORKSPACE_READ: &str = "workspace.read";
    pub const WORKSPACE_ARRANGE: &str = "workspace.arrange";
    pub const WORKSPACE_CLOSE_PANE: &str = "workspace.closePane";
    pub const PREVIEW_OPEN: &str = "preview.open";
    pub const TERMINAL_OPEN: &str = "terminal.open";
    pub const TERMINAL_LIST: &str = "terminal.list";
    pub const TERMINAL_ATTACH: &str = "terminal.attach";
    pub const TERMINAL_FOCUS: &str = "terminal.focus";
    pub const TERMINAL_FIT: &str = "terminal.fit";
    pub const TERMINAL_DETACH: &str = "terminal.detach";
    pub const TERMINAL_INPUT: &str = "terminal.input";
    pub const TERMINAL_HISTORY: &str = "terminal.history";
    pub const TERMINAL_READ: &str = "terminal.read";
    pub const TERMINAL_CLOSE: &str = "terminal.close";
    pub const TERMINAL_RENAME: &str = "terminal.rename";
    pub const TERMINAL_RESUME_SETTINGS: &str = "terminal.resumeSettings";
    pub const TERMINAL_SET_RESUME_SETTINGS: &str = "terminal.setResumeSettings";
    pub const TERMINAL_FORGET_SAVED: &str = "terminal.forgetSaved";
    pub const ALL: &[&str] = &[
        SESSION_AUTHENTICATE,
        AUTH_SESSION,
        SESSION_REFRESH,
        SERVER_HEALTH,
        SERVER_REACH,
        SERVER_ACTIVITY,
        SERVER_DRAIN,
        SERVER_REOPEN,
        TAB_OPEN,
        REFERENCE_OPEN,
        FOLLOWS_STOP,
        CONVERSATION_SET_USAGE_LIMIT_AUTO_CONTINUE,
        WORKSPACE_PUBLISH,
        WORKSPACE_ANSWER,
        WORKSPACE_READ,
        WORKSPACE_ARRANGE,
        WORKSPACE_CLOSE_PANE,
        PREVIEW_OPEN,
        TERMINAL_OPEN,
        TERMINAL_LIST,
        TERMINAL_ATTACH,
        TERMINAL_FOCUS,
        TERMINAL_FIT,
        TERMINAL_DETACH,
        TERMINAL_INPUT,
        TERMINAL_HISTORY,
        TERMINAL_READ,
        TERMINAL_CLOSE,
        TERMINAL_RENAME,
        TERMINAL_RESUME_SETTINGS,
        TERMINAL_SET_RESUME_SETTINGS,
        TERMINAL_FORGET_SAVED,
    ];
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ServerHealthError {}
impl ErrorCode for ServerHealthError {
    fn code(&self) -> &'static str {
        match *self {}
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ServerReachError {}
impl ErrorCode for ServerReachError {
    fn code(&self) -> &'static str {
        match *self {}
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ServerActivityError {}
impl ErrorCode for ServerActivityError {
    fn code(&self) -> &'static str {
        match *self {}
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ServerDrainError {}
impl ErrorCode for ServerDrainError {
    fn code(&self) -> &'static str {
        match *self {}
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ServerReopenError {}
impl ErrorCode for ServerReopenError {
    fn code(&self) -> &'static str {
        match *self {}
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReferenceOpenError {
    NotFound,
}
impl ErrorCode for ReferenceOpenError {
    fn code(&self) -> &'static str {
        match *self {
            Self::NotFound => "not_found",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FollowsStopError {}
impl ErrorCode for FollowsStopError {
    fn code(&self) -> &'static str {
        match *self {}
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConversationSetUsageLimitAutoContinueError {}
impl ErrorCode for ConversationSetUsageLimitAutoContinueError {
    fn code(&self) -> &'static str {
        match *self {}
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorkspacePublishError {}
impl ErrorCode for WorkspacePublishError {
    fn code(&self) -> &'static str {
        match *self {}
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorkspaceAnswerError {}
impl ErrorCode for WorkspaceAnswerError {
    fn code(&self) -> &'static str {
        match *self {}
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorkspaceReadError {}
impl ErrorCode for WorkspaceReadError {
    fn code(&self) -> &'static str {
        match *self {}
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorkspaceArrangeError {
    ConversationNotFound,
    WindowUnavailable,
    WindowBusy,
    WindowNotAnswering,
    AuditUnavailable,
    ConversationNotListed,
    NotOnScreen,
    TabNotFound,
    NoSessionList,
    NoChatFocused,
    NoRoom,
    Covered,
}
impl ErrorCode for WorkspaceArrangeError {
    fn code(&self) -> &'static str {
        match *self {
            Self::ConversationNotFound => "conversation_not_found",
            Self::WindowUnavailable => "window_unavailable",
            Self::WindowBusy => "window_busy",
            Self::WindowNotAnswering => "window_not_answering",
            Self::AuditUnavailable => "audit_unavailable",
            Self::ConversationNotListed => "conversation_not_listed",
            Self::NotOnScreen => "not_on_screen",
            Self::TabNotFound => "tab_not_found",
            Self::NoSessionList => "no_session_list",
            Self::NoChatFocused => "no_chat_focused",
            Self::NoRoom => "no_room",
            Self::Covered => "covered",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorkspaceClosePaneError {
    ConversationNotFound,
    WindowUnavailable,
    WindowBusy,
    WindowNotAnswering,
    AuditUnavailable,
    ConversationNotListed,
    NotOnScreen,
    TabNotFound,
    NoSessionList,
    NoChatFocused,
    NoRoom,
    Covered,
}
impl ErrorCode for WorkspaceClosePaneError {
    fn code(&self) -> &'static str {
        match *self {
            Self::ConversationNotFound => "conversation_not_found",
            Self::WindowUnavailable => "window_unavailable",
            Self::WindowBusy => "window_busy",
            Self::WindowNotAnswering => "window_not_answering",
            Self::AuditUnavailable => "audit_unavailable",
            Self::ConversationNotListed => "conversation_not_listed",
            Self::NotOnScreen => "not_on_screen",
            Self::TabNotFound => "tab_not_found",
            Self::NoSessionList => "no_session_list",
            Self::NoChatFocused => "no_chat_focused",
            Self::NoRoom => "no_room",
            Self::Covered => "covered",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PreviewOpenError {
    PreviewUnavailable,
    PreviewServiceUnavailable,
    PreviewLimit,
}
impl ErrorCode for PreviewOpenError {
    fn code(&self) -> &'static str {
        match *self {
            Self::PreviewUnavailable => "preview_unavailable",
            Self::PreviewServiceUnavailable => "preview_service_unavailable",
            Self::PreviewLimit => "preview_limit",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TerminalOpenError {
    TerminalUnavailable,
    ChannelNotFound,
    ConversationNotFound,
    TerminalFolderMissing,
    TerminalLimit,
    TerminalStartFailed,
    TerminalNotFound,
}
impl ErrorCode for TerminalOpenError {
    fn code(&self) -> &'static str {
        match *self {
            Self::TerminalUnavailable => "terminal_unavailable",
            Self::ChannelNotFound => "channel_not_found",
            Self::ConversationNotFound => "conversation_not_found",
            Self::TerminalFolderMissing => "terminal_folder_missing",
            Self::TerminalLimit => "terminal_limit",
            Self::TerminalStartFailed => "terminal_start_failed",
            Self::TerminalNotFound => "terminal_not_found",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TerminalListError {
    TerminalUnavailable,
}
impl ErrorCode for TerminalListError {
    fn code(&self) -> &'static str {
        match *self {
            Self::TerminalUnavailable => "terminal_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TerminalAttachError {
    TerminalUnavailable,
    TerminalNotFound,
    TerminalLimit,
}
impl ErrorCode for TerminalAttachError {
    fn code(&self) -> &'static str {
        match *self {
            Self::TerminalUnavailable => "terminal_unavailable",
            Self::TerminalNotFound => "terminal_not_found",
            Self::TerminalLimit => "terminal_limit",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TerminalFocusError {
    TerminalUnavailable,
    TerminalNotFound,
}
impl ErrorCode for TerminalFocusError {
    fn code(&self) -> &'static str {
        match *self {
            Self::TerminalUnavailable => "terminal_unavailable",
            Self::TerminalNotFound => "terminal_not_found",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TerminalFitError {
    TerminalUnavailable,
    TerminalNotFound,
}
impl ErrorCode for TerminalFitError {
    fn code(&self) -> &'static str {
        match *self {
            Self::TerminalUnavailable => "terminal_unavailable",
            Self::TerminalNotFound => "terminal_not_found",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TerminalDetachError {
    TerminalUnavailable,
    TerminalNotFound,
}
impl ErrorCode for TerminalDetachError {
    fn code(&self) -> &'static str {
        match *self {
            Self::TerminalUnavailable => "terminal_unavailable",
            Self::TerminalNotFound => "terminal_not_found",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TerminalInputError {
    TerminalUnavailable,
    TerminalNotFound,
}
impl ErrorCode for TerminalInputError {
    fn code(&self) -> &'static str {
        match *self {
            Self::TerminalUnavailable => "terminal_unavailable",
            Self::TerminalNotFound => "terminal_not_found",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TerminalHistoryError {
    TerminalUnavailable,
    TerminalNotFound,
}
impl ErrorCode for TerminalHistoryError {
    fn code(&self) -> &'static str {
        match *self {
            Self::TerminalUnavailable => "terminal_unavailable",
            Self::TerminalNotFound => "terminal_not_found",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TerminalReadError {
    TerminalUnavailable,
    TerminalNotFound,
    TerminalLimit,
}
impl ErrorCode for TerminalReadError {
    fn code(&self) -> &'static str {
        match *self {
            Self::TerminalUnavailable => "terminal_unavailable",
            Self::TerminalNotFound => "terminal_not_found",
            Self::TerminalLimit => "terminal_limit",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TerminalCloseError {
    TerminalUnavailable,
    TerminalNotFound,
    TerminalResumeStorageUnavailable,
}
impl ErrorCode for TerminalCloseError {
    fn code(&self) -> &'static str {
        match *self {
            Self::TerminalUnavailable => "terminal_unavailable",
            Self::TerminalNotFound => "terminal_not_found",
            Self::TerminalResumeStorageUnavailable => "terminal_resume_storage_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TerminalRenameError {
    TerminalUnavailable,
    TerminalNotFound,
    TerminalClosing,
    TerminalResumeStorageUnavailable,
}
impl ErrorCode for TerminalRenameError {
    fn code(&self) -> &'static str {
        match *self {
            Self::TerminalUnavailable => "terminal_unavailable",
            Self::TerminalNotFound => "terminal_not_found",
            Self::TerminalClosing => "terminal_closing",
            Self::TerminalResumeStorageUnavailable => "terminal_resume_storage_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TerminalResumeSettingsError {
    TerminalUnavailable,
}
impl ErrorCode for TerminalResumeSettingsError {
    fn code(&self) -> &'static str {
        match *self {
            Self::TerminalUnavailable => "terminal_unavailable",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TerminalSetResumeSettingsError {
    TerminalUnavailable,
    TerminalResumeStorageUnavailable,
    TerminalResumeRulesLimit,
    TerminalResumeRuleInvalid(shapes::TerminalResumeRuleDetails),
}
impl ErrorCode for TerminalSetResumeSettingsError {
    fn code(&self) -> &'static str {
        match self {
            Self::TerminalUnavailable => "terminal_unavailable",
            Self::TerminalResumeStorageUnavailable => "terminal_resume_storage_unavailable",
            Self::TerminalResumeRulesLimit => "terminal_resume_rules_limit",
            Self::TerminalResumeRuleInvalid(_) => "terminal_resume_rule_invalid",
        }
    }
    fn details(&self) -> Option<Value> {
        match self {
            Self::TerminalResumeRuleInvalid(details) => Some(json!(details)),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TerminalForgetSavedError {
    TerminalUnavailable,
    TerminalNotFound,
    TerminalResumeStorageUnavailable,
}
impl ErrorCode for TerminalForgetSavedError {
    fn code(&self) -> &'static str {
        match *self {
            Self::TerminalUnavailable => "terminal_unavailable",
            Self::TerminalNotFound => "terminal_not_found",
            Self::TerminalResumeStorageUnavailable => "terminal_resume_storage_unavailable",
        }
    }
}
pub struct SessionAuthenticate;
impl Method for SessionAuthenticate {
    const NAME: &'static str = names::SESSION_AUTHENTICATE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = None;
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = nessa_product_values::shapes::SessionAuthenticateParams;
    type Answer = nessa_product_values::shapes::ProductSessionReady;
    type Error = UnlistedCode;
}
pub struct AuthSession;
impl Method for AuthSession {
    const NAME: &'static str = names::AUTH_SESSION;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = None;
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = nessa_product_values::shapes::ProductSessionReady;
    type Error = UnlistedCode;
}
pub struct SessionRefresh;
impl Method for SessionRefresh {
    const NAME: &'static str = names::SESSION_REFRESH;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = None;
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = nessa_product_values::shapes::SessionRefreshParams;
    type Answer = nessa_product_values::shapes::ProductSessionReady;
    type Error = UnlistedCode;
}
pub struct ServerHealth;
impl Method for ServerHealth {
    const NAME: &'static str = names::SERVER_HEALTH;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = shapes::ServerHealthResult;
    type Error = ServerHealthError;
}
pub struct ServerReach;
impl Method for ServerReach {
    const NAME: &'static str = names::SERVER_REACH;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = shapes::ServerReachResult;
    type Error = ServerReachError;
}
pub struct ServerActivity;
impl Method for ServerActivity {
    const NAME: &'static str = names::SERVER_ACTIVITY;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = shapes::ServerActivityResult;
    type Error = ServerActivityError;
}
pub struct ServerDrain;
impl Method for ServerDrain {
    const NAME: &'static str = names::SERVER_DRAIN;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = shapes::ServerDrainResult;
    type Error = ServerDrainError;
}
pub struct ServerReopen;
impl Method for ServerReopen {
    const NAME: &'static str = names::SERVER_REOPEN;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = nessa_product_values::shapes::EmptyResult;
    type Error = ServerReopenError;
}
pub struct TabOpen;
impl Method for TabOpen {
    const NAME: &'static str = names::TAB_OPEN;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Controls;
    const GRANT: Option<&'static str> = Some("window.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::TabOpenParams;
    type Answer = shapes::TabOpenResult;
    type Error = shapes::TabErrorCode;
}
pub struct ReferenceOpen;
impl Method for ReferenceOpen {
    const NAME: &'static str = names::REFERENCE_OPEN;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Controls;
    const GRANT: Option<&'static str> = Some("window.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ReferenceOpenParams;
    type Answer = shapes::ReferenceOpenResult;
    type Error = ReferenceOpenError;
}
pub struct FollowsStop;
impl Method for FollowsStop {
    const NAME: &'static str = names::FOLLOWS_STOP;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = None;
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::FollowsStopParams;
    type Answer = nessa_product_values::shapes::EmptyResult;
    type Error = FollowsStopError;
}
pub struct ConversationSetUsageLimitAutoContinue;
impl Method for ConversationSetUsageLimitAutoContinue {
    const NAME: &'static str = names::CONVERSATION_SET_USAGE_LIMIT_AUTO_CONTINUE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ConversationSetUsageLimitAutoContinueParams;
    type Answer = shapes::ConversationSetUsageLimitAutoContinueResult;
    type Error = ConversationSetUsageLimitAutoContinueError;
}
pub struct WorkspacePublish;
impl Method for WorkspacePublish {
    const NAME: &'static str = names::WORKSPACE_PUBLISH;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("window.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::WorkspacePublishParams;
    type Answer = shapes::WorkspacePublishResult;
    type Error = WorkspacePublishError;
}
pub struct WorkspaceAnswer;
impl Method for WorkspaceAnswer {
    const NAME: &'static str = names::WORKSPACE_ANSWER;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("window.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::WorkspaceAnswerParams;
    type Answer = shapes::WorkspaceAnswerResult;
    type Error = WorkspaceAnswerError;
}
pub struct WorkspaceRead;
impl Method for WorkspaceRead {
    const NAME: &'static str = names::WORKSPACE_READ;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("window.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = shapes::WorkspaceReadResult;
    type Error = WorkspaceReadError;
}
pub struct WorkspaceArrange;
impl Method for WorkspaceArrange {
    const NAME: &'static str = names::WORKSPACE_ARRANGE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("window.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::WorkspaceArrangeParams;
    type Answer = shapes::WorkspaceControlResult;
    type Error = WorkspaceArrangeError;
}
pub struct WorkspaceClosePane;
impl Method for WorkspaceClosePane {
    const NAME: &'static str = names::WORKSPACE_CLOSE_PANE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("window.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::WorkspaceClosePaneParams;
    type Answer = shapes::WorkspaceControlResult;
    type Error = WorkspaceClosePaneError;
}
pub struct PreviewOpen;
impl Method for PreviewOpen {
    const NAME: &'static str = names::PREVIEW_OPEN;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("window.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::PreviewOpenParams;
    type Answer = shapes::PreviewOpenResult;
    type Error = PreviewOpenError;
}
pub struct TerminalOpen;
impl Method for TerminalOpen {
    const NAME: &'static str = names::TERMINAL_OPEN;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("terminals.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::TerminalOpenParams;
    type Answer = shapes::TerminalOpenResult;
    type Error = TerminalOpenError;
}
pub struct TerminalList;
impl Method for TerminalList {
    const NAME: &'static str = names::TERMINAL_LIST;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("terminals.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = shapes::TerminalListResult;
    type Error = TerminalListError;
}
pub struct TerminalAttach;
impl Method for TerminalAttach {
    const NAME: &'static str = names::TERMINAL_ATTACH;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("terminals.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::TerminalViewParams;
    type Answer = nessa_product_values::shapes::EmptyResult;
    type Error = TerminalAttachError;
}
pub struct TerminalFocus;
impl Method for TerminalFocus {
    const NAME: &'static str = names::TERMINAL_FOCUS;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("terminals.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::TerminalViewParams;
    type Answer = nessa_product_values::shapes::EmptyResult;
    type Error = TerminalFocusError;
}
pub struct TerminalFit;
impl Method for TerminalFit {
    const NAME: &'static str = names::TERMINAL_FIT;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("terminals.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::TerminalViewParams;
    type Answer = nessa_product_values::shapes::EmptyResult;
    type Error = TerminalFitError;
}
pub struct TerminalDetach;
impl Method for TerminalDetach {
    const NAME: &'static str = names::TERMINAL_DETACH;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("terminals.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::TerminalDetachParams;
    type Answer = nessa_product_values::shapes::EmptyResult;
    type Error = TerminalDetachError;
}
pub struct TerminalInput;
impl Method for TerminalInput {
    const NAME: &'static str = names::TERMINAL_INPUT;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("terminals.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::TerminalInputParams;
    type Answer = nessa_product_values::shapes::EmptyResult;
    type Error = TerminalInputError;
}
pub struct TerminalHistory;
impl Method for TerminalHistory {
    const NAME: &'static str = names::TERMINAL_HISTORY;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("terminals.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::TerminalHistoryParams;
    type Answer = nessa_product_values::shapes::EmptyResult;
    type Error = TerminalHistoryError;
}
pub struct TerminalRead;
impl Method for TerminalRead {
    const NAME: &'static str = names::TERMINAL_READ;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("terminals.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::TerminalReadParams;
    type Answer = shapes::TerminalReadResult;
    type Error = TerminalReadError;
}
pub struct TerminalClose;
impl Method for TerminalClose {
    const NAME: &'static str = names::TERMINAL_CLOSE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("terminals.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::TerminalCloseParams;
    type Answer = nessa_product_values::shapes::EmptyResult;
    type Error = TerminalCloseError;
}
pub struct TerminalRename;
impl Method for TerminalRename {
    const NAME: &'static str = names::TERMINAL_RENAME;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("terminals.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::TerminalRenameParams;
    type Answer = nessa_product_values::shapes::EmptyResult;
    type Error = TerminalRenameError;
}
pub struct TerminalResumeSettings;
impl Method for TerminalResumeSettings {
    const NAME: &'static str = names::TERMINAL_RESUME_SETTINGS;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("terminals.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = shapes::TerminalResumeState;
    type Error = TerminalResumeSettingsError;
}
pub struct TerminalSetResumeSettings;
impl Method for TerminalSetResumeSettings {
    const NAME: &'static str = names::TERMINAL_SET_RESUME_SETTINGS;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("terminals.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::TerminalResumeSettings;
    type Answer = shapes::TerminalResumeState;
    type Error = TerminalSetResumeSettingsError;
}
pub struct TerminalForgetSaved;
impl Method for TerminalForgetSaved {
    const NAME: &'static str = names::TERMINAL_FORGET_SAVED;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("terminals.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::TerminalForgetSavedParams;
    type Answer = shapes::TerminalResumeState;
    type Error = TerminalForgetSavedError;
}
