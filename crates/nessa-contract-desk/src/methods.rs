#![allow(clippy::enum_variant_names)]
use std::time::Duration;

use nessa_product_values::{ErrorCode, Method, NoParams, ProductLane, TimeLimit, UnlistedCode};
use serde_json::{json, Value};

use crate::shapes;

pub mod names {
    pub const CONNECTION_AUTHENTICATE: &str = "connection.authenticate";
    pub const CONNECTION_GET: &str = "connection.get";
    pub const CONNECTION_REFRESH: &str = "connection.refresh";
    pub const GATEWAY_GET_HEALTH: &str = "gateway.getHealth";
    pub const GATEWAY_GET_REACH: &str = "gateway.getReach";
    pub const GATEWAY_GET_ACTIVITY: &str = "gateway.getActivity";
    pub const GATEWAY_DRAIN: &str = "gateway.drain";
    pub const GATEWAY_REOPEN: &str = "gateway.reopen";
    pub const WINDOW_OPEN_TAB: &str = "window.openTab";
    pub const WINDOW_SHOW: &str = "window.show";
    pub const FOLLOWS_STOP: &str = "follows.stop";
    pub const GATEWAY_SET_AUTO_CONTINUE: &str = "gateway.setAutoContinue";
    pub const WINDOW_PUBLISH: &str = "window.publish";
    pub const WINDOW_ANSWER: &str = "window.answer";
    pub const WINDOW_GET: &str = "window.get";
    pub const WINDOW_ARRANGE: &str = "window.arrange";
    pub const WINDOW_CLOSE_PANE: &str = "window.closePane";
    pub const PREVIEWS_OPEN: &str = "previews.open";
    pub const TERMINALS_OPEN: &str = "terminals.open";
    pub const TERMINALS_LIST: &str = "terminals.list";
    pub const TERMINALS_ATTACH: &str = "terminals.attach";
    pub const TERMINALS_FOCUS: &str = "terminals.focus";
    pub const TERMINALS_FIT: &str = "terminals.fit";
    pub const TERMINALS_DETACH: &str = "terminals.detach";
    pub const TERMINALS_WRITE: &str = "terminals.write";
    pub const TERMINALS_GET_HISTORY: &str = "terminals.getHistory";
    pub const TERMINALS_GET_TEXT: &str = "terminals.getText";
    pub const TERMINALS_CLOSE: &str = "terminals.close";
    pub const TERMINALS_RENAME: &str = "terminals.rename";
    pub const TERMINALS_GET_RESUME_SETTINGS: &str = "terminals.getResumeSettings";
    pub const TERMINALS_SET_RESUME_SETTINGS: &str = "terminals.setResumeSettings";
    pub const TERMINALS_DELETE_SAVED: &str = "terminals.deleteSaved";
    pub const LOCAL_PAGES_REQUEST: &str = "localPages.request";
    pub const LOCAL_PAGES_READ: &str = "localPages.read";
    pub const WINDOW_PUBLISH_BROWSER_PAGES: &str = "window.publishBrowserPages";
    pub const BROWSER_PAGES_LIST: &str = "browserPages.list";
    pub const BOOKMARKS_LIST: &str = "bookmarks.list";
    pub const BOOKMARKS_FOLLOW: &str = "bookmarks.follow";
    pub const BOOKMARKS_CHANGE: &str = "bookmarks.change";
    pub const SERVICES_LIST: &str = "services.list";
    pub const SERVICES_START: &str = "services.start";
    pub const SERVICES_STOP: &str = "services.stop";
    pub const SERVICES_REMOVE: &str = "services.remove";
    pub const SERVICES_GET_LOG: &str = "services.getLog";
    pub const ALL: &[&str] = &[
        CONNECTION_AUTHENTICATE,
        CONNECTION_GET,
        CONNECTION_REFRESH,
        GATEWAY_GET_HEALTH,
        GATEWAY_GET_REACH,
        GATEWAY_GET_ACTIVITY,
        GATEWAY_DRAIN,
        GATEWAY_REOPEN,
        WINDOW_OPEN_TAB,
        WINDOW_SHOW,
        FOLLOWS_STOP,
        GATEWAY_SET_AUTO_CONTINUE,
        WINDOW_PUBLISH,
        WINDOW_ANSWER,
        WINDOW_GET,
        WINDOW_ARRANGE,
        WINDOW_CLOSE_PANE,
        PREVIEWS_OPEN,
        TERMINALS_OPEN,
        TERMINALS_LIST,
        TERMINALS_ATTACH,
        TERMINALS_FOCUS,
        TERMINALS_FIT,
        TERMINALS_DETACH,
        TERMINALS_WRITE,
        TERMINALS_GET_HISTORY,
        TERMINALS_GET_TEXT,
        TERMINALS_CLOSE,
        TERMINALS_RENAME,
        TERMINALS_GET_RESUME_SETTINGS,
        TERMINALS_SET_RESUME_SETTINGS,
        TERMINALS_DELETE_SAVED,
        LOCAL_PAGES_REQUEST,
        LOCAL_PAGES_READ,
        WINDOW_PUBLISH_BROWSER_PAGES,
        BROWSER_PAGES_LIST,
        BOOKMARKS_LIST,
        BOOKMARKS_FOLLOW,
        BOOKMARKS_CHANGE,
        SERVICES_LIST,
        SERVICES_START,
        SERVICES_STOP,
        SERVICES_REMOVE,
        SERVICES_GET_LOG,
    ];
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GatewayGetHealthError {}
impl ErrorCode for GatewayGetHealthError {
    fn code(&self) -> &'static str {
        match *self {}
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GatewayGetReachError {}
impl ErrorCode for GatewayGetReachError {
    fn code(&self) -> &'static str {
        match *self {}
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GatewayGetActivityError {}
impl ErrorCode for GatewayGetActivityError {
    fn code(&self) -> &'static str {
        match *self {}
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GatewayDrainError {}
impl ErrorCode for GatewayDrainError {
    fn code(&self) -> &'static str {
        match *self {}
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GatewayReopenError {}
impl ErrorCode for GatewayReopenError {
    fn code(&self) -> &'static str {
        match *self {}
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowShowError {
    NotFound,
}
impl ErrorCode for WindowShowError {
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
pub enum GatewaySetAutoContinueError {}
impl ErrorCode for GatewaySetAutoContinueError {
    fn code(&self) -> &'static str {
        match *self {}
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowPublishError {}
impl ErrorCode for WindowPublishError {
    fn code(&self) -> &'static str {
        match *self {}
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowAnswerError {}
impl ErrorCode for WindowAnswerError {
    fn code(&self) -> &'static str {
        match *self {}
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowGetError {}
impl ErrorCode for WindowGetError {
    fn code(&self) -> &'static str {
        match *self {}
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowArrangeError {
    SessionNotFound,
    WindowUnavailable,
    WindowBusy,
    WindowNotAnswering,
    AuditUnavailable,
    SessionNotListed,
    NotOnScreen,
    TabNotFound,
    NoSessionList,
    NoSessionFocused,
    NoRoom,
    Covered,
}
impl ErrorCode for WindowArrangeError {
    fn code(&self) -> &'static str {
        match *self {
            Self::SessionNotFound => "session_not_found",
            Self::WindowUnavailable => "window_unavailable",
            Self::WindowBusy => "window_busy",
            Self::WindowNotAnswering => "window_not_answering",
            Self::AuditUnavailable => "audit_unavailable",
            Self::SessionNotListed => "session_not_listed",
            Self::NotOnScreen => "not_on_screen",
            Self::TabNotFound => "tab_not_found",
            Self::NoSessionList => "no_session_list",
            Self::NoSessionFocused => "no_session_focused",
            Self::NoRoom => "no_room",
            Self::Covered => "covered",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowClosePaneError {
    SessionNotFound,
    WindowUnavailable,
    WindowBusy,
    WindowNotAnswering,
    AuditUnavailable,
    SessionNotListed,
    NotOnScreen,
    TabNotFound,
    NoSessionList,
    NoSessionFocused,
    NoRoom,
    Covered,
}
impl ErrorCode for WindowClosePaneError {
    fn code(&self) -> &'static str {
        match *self {
            Self::SessionNotFound => "session_not_found",
            Self::WindowUnavailable => "window_unavailable",
            Self::WindowBusy => "window_busy",
            Self::WindowNotAnswering => "window_not_answering",
            Self::AuditUnavailable => "audit_unavailable",
            Self::SessionNotListed => "session_not_listed",
            Self::NotOnScreen => "not_on_screen",
            Self::TabNotFound => "tab_not_found",
            Self::NoSessionList => "no_session_list",
            Self::NoSessionFocused => "no_session_focused",
            Self::NoRoom => "no_room",
            Self::Covered => "covered",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PreviewsOpenError {
    PreviewUnavailable,
    PreviewServiceUnavailable,
    PreviewLimit,
}
impl ErrorCode for PreviewsOpenError {
    fn code(&self) -> &'static str {
        match *self {
            Self::PreviewUnavailable => "preview_unavailable",
            Self::PreviewServiceUnavailable => "preview_service_unavailable",
            Self::PreviewLimit => "preview_limit",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TerminalsOpenError {
    ProjectNotFound,
    SessionNotFound,
    TerminalFolderMissing,
    TerminalLimitReached,
    TerminalStartFailed,
    TerminalNotFound,
}
impl ErrorCode for TerminalsOpenError {
    fn code(&self) -> &'static str {
        match *self {
            Self::ProjectNotFound => "project_not_found",
            Self::SessionNotFound => "session_not_found",
            Self::TerminalFolderMissing => "terminal_folder_missing",
            Self::TerminalLimitReached => "terminal_limit_reached",
            Self::TerminalStartFailed => "terminal_start_failed",
            Self::TerminalNotFound => "terminal_not_found",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TerminalsListError {}
impl ErrorCode for TerminalsListError {
    fn code(&self) -> &'static str {
        match *self {}
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TerminalsAttachError {
    TerminalNotFound,
    TerminalLimitReached,
}
impl ErrorCode for TerminalsAttachError {
    fn code(&self) -> &'static str {
        match *self {
            Self::TerminalNotFound => "terminal_not_found",
            Self::TerminalLimitReached => "terminal_limit_reached",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TerminalsFocusError {
    TerminalNotFound,
}
impl ErrorCode for TerminalsFocusError {
    fn code(&self) -> &'static str {
        match *self {
            Self::TerminalNotFound => "terminal_not_found",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TerminalsFitError {
    TerminalNotFound,
}
impl ErrorCode for TerminalsFitError {
    fn code(&self) -> &'static str {
        match *self {
            Self::TerminalNotFound => "terminal_not_found",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TerminalsDetachError {
    TerminalNotFound,
}
impl ErrorCode for TerminalsDetachError {
    fn code(&self) -> &'static str {
        match *self {
            Self::TerminalNotFound => "terminal_not_found",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TerminalsWriteError {
    TerminalNotFound,
}
impl ErrorCode for TerminalsWriteError {
    fn code(&self) -> &'static str {
        match *self {
            Self::TerminalNotFound => "terminal_not_found",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TerminalsGetHistoryError {
    TerminalNotFound,
}
impl ErrorCode for TerminalsGetHistoryError {
    fn code(&self) -> &'static str {
        match *self {
            Self::TerminalNotFound => "terminal_not_found",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TerminalsGetTextError {
    TerminalNotFound,
    TerminalLimitReached,
}
impl ErrorCode for TerminalsGetTextError {
    fn code(&self) -> &'static str {
        match *self {
            Self::TerminalNotFound => "terminal_not_found",
            Self::TerminalLimitReached => "terminal_limit_reached",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TerminalsCloseError {
    TerminalNotFound,
    TerminalResumeUnavailable,
}
impl ErrorCode for TerminalsCloseError {
    fn code(&self) -> &'static str {
        match *self {
            Self::TerminalNotFound => "terminal_not_found",
            Self::TerminalResumeUnavailable => "terminal_resume_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TerminalsRenameError {
    TerminalNotFound,
    TerminalClosing,
    TerminalResumeUnavailable,
}
impl ErrorCode for TerminalsRenameError {
    fn code(&self) -> &'static str {
        match *self {
            Self::TerminalNotFound => "terminal_not_found",
            Self::TerminalClosing => "terminal_closing",
            Self::TerminalResumeUnavailable => "terminal_resume_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TerminalsGetResumeSettingsError {}
impl ErrorCode for TerminalsGetResumeSettingsError {
    fn code(&self) -> &'static str {
        match *self {}
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TerminalsSetResumeSettingsError {
    TerminalResumeUnavailable,
    TerminalResumeRuleLimitReached,
    TerminalResumeRuleInvalid(shapes::TerminalResumeRuleDetails),
}
impl ErrorCode for TerminalsSetResumeSettingsError {
    fn code(&self) -> &'static str {
        match self {
            Self::TerminalResumeUnavailable => "terminal_resume_unavailable",
            Self::TerminalResumeRuleLimitReached => "terminal_resume_rule_limit_reached",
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
pub enum TerminalsDeleteSavedError {
    TerminalNotFound,
    TerminalResumeUnavailable,
}
impl ErrorCode for TerminalsDeleteSavedError {
    fn code(&self) -> &'static str {
        match *self {
            Self::TerminalNotFound => "terminal_not_found",
            Self::TerminalResumeUnavailable => "terminal_resume_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LocalPagesRequestError {
    ProjectNotFound,
    LocalPageUnreachable,
    LocalPageTimeout,
    LocalPagePortRefused,
}
impl ErrorCode for LocalPagesRequestError {
    fn code(&self) -> &'static str {
        match *self {
            Self::ProjectNotFound => "project_not_found",
            Self::LocalPageUnreachable => "local_page_unreachable",
            Self::LocalPageTimeout => "local_page_timeout",
            Self::LocalPagePortRefused => "local_page_port_refused",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LocalPagesReadError {
    LocalPageAnswerGone,
}
impl ErrorCode for LocalPagesReadError {
    fn code(&self) -> &'static str {
        match *self {
            Self::LocalPageAnswerGone => "local_page_answer_gone",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowPublishBrowserPagesError {}
impl ErrorCode for WindowPublishBrowserPagesError {
    fn code(&self) -> &'static str {
        match *self {}
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BrowserPagesListError {
    ProjectNotFound,
}
impl ErrorCode for BrowserPagesListError {
    fn code(&self) -> &'static str {
        match *self {
            Self::ProjectNotFound => "project_not_found",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BookmarksListError {}
impl ErrorCode for BookmarksListError {
    fn code(&self) -> &'static str {
        match *self {}
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BookmarksFollowError {
    FollowLimitReached,
}
impl ErrorCode for BookmarksFollowError {
    fn code(&self) -> &'static str {
        match *self {
            Self::FollowLimitReached => "follow_limit_reached",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BookmarksChangeError {
    BookmarkNotFound,
    BookmarkFolderNotFound,
    BookmarkPlaceGone,
    BookmarkInsideItself,
    BookmarkTooDeep,
    BookmarkIdTaken,
    BookmarksFull,
    BookmarkFoldersFull,
}
impl ErrorCode for BookmarksChangeError {
    fn code(&self) -> &'static str {
        match *self {
            Self::BookmarkNotFound => "bookmark_not_found",
            Self::BookmarkFolderNotFound => "bookmark_folder_not_found",
            Self::BookmarkPlaceGone => "bookmark_place_gone",
            Self::BookmarkInsideItself => "bookmark_inside_itself",
            Self::BookmarkTooDeep => "bookmark_too_deep",
            Self::BookmarkIdTaken => "bookmark_id_taken",
            Self::BookmarksFull => "bookmarks_full",
            Self::BookmarkFoldersFull => "bookmark_folders_full",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ServicesListError {
    SessionNotFound,
}
impl ErrorCode for ServicesListError {
    fn code(&self) -> &'static str {
        match *self {
            Self::SessionNotFound => "session_not_found",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ServicesStartError {
    SessionNotFound,
    ServiceNotFound,
    ServicePortTaken,
    ServiceIsStopping,
    ServiceRunsAlready,
    ServicesTooMany,
    ServiceCannotRunHere,
}
impl ErrorCode for ServicesStartError {
    fn code(&self) -> &'static str {
        match *self {
            Self::SessionNotFound => "session_not_found",
            Self::ServiceNotFound => "service_not_found",
            Self::ServicePortTaken => "service_port_taken",
            Self::ServiceIsStopping => "service_is_stopping",
            Self::ServiceRunsAlready => "service_runs_already",
            Self::ServicesTooMany => "services_too_many",
            Self::ServiceCannotRunHere => "service_cannot_run_here",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ServicesStopError {
    SessionNotFound,
    ServiceNotFound,
    ServiceStillRuns,
}
impl ErrorCode for ServicesStopError {
    fn code(&self) -> &'static str {
        match *self {
            Self::SessionNotFound => "session_not_found",
            Self::ServiceNotFound => "service_not_found",
            Self::ServiceStillRuns => "service_still_runs",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ServicesRemoveError {
    SessionNotFound,
    ServiceNotFound,
    ServiceStillRuns,
}
impl ErrorCode for ServicesRemoveError {
    fn code(&self) -> &'static str {
        match *self {
            Self::SessionNotFound => "session_not_found",
            Self::ServiceNotFound => "service_not_found",
            Self::ServiceStillRuns => "service_still_runs",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ServicesGetLogError {
    SessionNotFound,
    ServiceNotFound,
}
impl ErrorCode for ServicesGetLogError {
    fn code(&self) -> &'static str {
        match *self {
            Self::SessionNotFound => "session_not_found",
            Self::ServiceNotFound => "service_not_found",
        }
    }
}
pub struct ConnectionAuthenticate;
impl Method for ConnectionAuthenticate {
    const NAME: &'static str = names::CONNECTION_AUTHENTICATE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = None;
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = nessa_product_values::shapes::ConnectionAuthenticateParams;
    type Answer = nessa_product_values::shapes::ConnectionReady;
    type Error = UnlistedCode;
}
pub struct ConnectionGet;
impl Method for ConnectionGet {
    const NAME: &'static str = names::CONNECTION_GET;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = None;
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = nessa_product_values::shapes::ConnectionReady;
    type Error = UnlistedCode;
}
pub struct ConnectionRefresh;
impl Method for ConnectionRefresh {
    const NAME: &'static str = names::CONNECTION_REFRESH;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = None;
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = nessa_product_values::shapes::ConnectionRefreshParams;
    type Answer = nessa_product_values::shapes::ConnectionReady;
    type Error = UnlistedCode;
}
pub struct GatewayGetHealth;
impl Method for GatewayGetHealth {
    const NAME: &'static str = names::GATEWAY_GET_HEALTH;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = shapes::ServerHealthResult;
    type Error = GatewayGetHealthError;
}
pub struct GatewayGetReach;
impl Method for GatewayGetReach {
    const NAME: &'static str = names::GATEWAY_GET_REACH;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = shapes::GatewayGetReachResult;
    type Error = GatewayGetReachError;
}
pub struct GatewayGetActivity;
impl Method for GatewayGetActivity {
    const NAME: &'static str = names::GATEWAY_GET_ACTIVITY;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = shapes::GatewayGetActivityResult;
    type Error = GatewayGetActivityError;
}
pub struct GatewayDrain;
impl Method for GatewayDrain {
    const NAME: &'static str = names::GATEWAY_DRAIN;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = shapes::GatewayDrainResult;
    type Error = GatewayDrainError;
}
pub struct GatewayReopen;
impl Method for GatewayReopen {
    const NAME: &'static str = names::GATEWAY_REOPEN;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = nessa_product_values::shapes::EmptyResult;
    type Error = GatewayReopenError;
}
pub struct WindowOpenTab;
impl Method for WindowOpenTab {
    const NAME: &'static str = names::WINDOW_OPEN_TAB;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Controls;
    const GRANT: Option<&'static str> = Some("window.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::WindowOpenTabParams;
    type Answer = shapes::WindowOpenTabResult;
    type Error = shapes::TabErrorCode;
}
pub struct WindowShow;
impl Method for WindowShow {
    const NAME: &'static str = names::WINDOW_SHOW;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Controls;
    const GRANT: Option<&'static str> = Some("window.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::WindowShowParams;
    type Answer = shapes::WindowShowResult;
    type Error = WindowShowError;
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
pub struct GatewaySetAutoContinue;
impl Method for GatewaySetAutoContinue {
    const NAME: &'static str = names::GATEWAY_SET_AUTO_CONTINUE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("machines.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::GatewaySetAutoContinueParams;
    type Answer = shapes::GatewaySetAutoContinueResult;
    type Error = GatewaySetAutoContinueError;
}
pub struct WindowPublish;
impl Method for WindowPublish {
    const NAME: &'static str = names::WINDOW_PUBLISH;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("window.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::WindowPublishParams;
    type Answer = shapes::WindowPublishResult;
    type Error = WindowPublishError;
}
pub struct WindowAnswer;
impl Method for WindowAnswer {
    const NAME: &'static str = names::WINDOW_ANSWER;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("window.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::WindowAnswerParams;
    type Answer = shapes::WindowAnswerResult;
    type Error = WindowAnswerError;
}
pub struct WindowGet;
impl Method for WindowGet {
    const NAME: &'static str = names::WINDOW_GET;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("window.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = shapes::WorkspaceReadResult;
    type Error = WindowGetError;
}
pub struct WindowArrange;
impl Method for WindowArrange {
    const NAME: &'static str = names::WINDOW_ARRANGE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("window.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::WindowArrangeParams;
    type Answer = shapes::WorkspaceControlResult;
    type Error = WindowArrangeError;
}
pub struct WindowClosePane;
impl Method for WindowClosePane {
    const NAME: &'static str = names::WINDOW_CLOSE_PANE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("window.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::WindowClosePaneParams;
    type Answer = shapes::WorkspaceControlResult;
    type Error = WindowClosePaneError;
}
pub struct PreviewsOpen;
impl Method for PreviewsOpen {
    const NAME: &'static str = names::PREVIEWS_OPEN;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("window.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::PreviewsOpenParams;
    type Answer = shapes::PreviewOpenResult;
    type Error = PreviewsOpenError;
}
pub struct TerminalsOpen;
impl Method for TerminalsOpen {
    const NAME: &'static str = names::TERMINALS_OPEN;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("terminals.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::TerminalsOpenParams;
    type Answer = shapes::TerminalsOpenResult;
    type Error = TerminalsOpenError;
}
pub struct TerminalsList;
impl Method for TerminalsList {
    const NAME: &'static str = names::TERMINALS_LIST;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("terminals.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = shapes::TerminalsListResult;
    type Error = TerminalsListError;
}
pub struct TerminalsAttach;
impl Method for TerminalsAttach {
    const NAME: &'static str = names::TERMINALS_ATTACH;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("terminals.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::TerminalViewParams;
    type Answer = nessa_product_values::shapes::EmptyResult;
    type Error = TerminalsAttachError;
}
pub struct TerminalsFocus;
impl Method for TerminalsFocus {
    const NAME: &'static str = names::TERMINALS_FOCUS;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("terminals.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::TerminalViewParams;
    type Answer = nessa_product_values::shapes::EmptyResult;
    type Error = TerminalsFocusError;
}
pub struct TerminalsFit;
impl Method for TerminalsFit {
    const NAME: &'static str = names::TERMINALS_FIT;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("terminals.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::TerminalViewParams;
    type Answer = nessa_product_values::shapes::EmptyResult;
    type Error = TerminalsFitError;
}
pub struct TerminalsDetach;
impl Method for TerminalsDetach {
    const NAME: &'static str = names::TERMINALS_DETACH;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("terminals.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::TerminalsDetachParams;
    type Answer = nessa_product_values::shapes::EmptyResult;
    type Error = TerminalsDetachError;
}
pub struct TerminalsWrite;
impl Method for TerminalsWrite {
    const NAME: &'static str = names::TERMINALS_WRITE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("terminals.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::TerminalsWriteParams;
    type Answer = nessa_product_values::shapes::EmptyResult;
    type Error = TerminalsWriteError;
}
pub struct TerminalsGetHistory;
impl Method for TerminalsGetHistory {
    const NAME: &'static str = names::TERMINALS_GET_HISTORY;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("terminals.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::TerminalsGetHistoryParams;
    type Answer = nessa_product_values::shapes::EmptyResult;
    type Error = TerminalsGetHistoryError;
}
pub struct TerminalsGetText;
impl Method for TerminalsGetText {
    const NAME: &'static str = names::TERMINALS_GET_TEXT;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("terminals.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::TerminalsGetTextParams;
    type Answer = shapes::TerminalsGetTextResult;
    type Error = TerminalsGetTextError;
}
pub struct TerminalsClose;
impl Method for TerminalsClose {
    const NAME: &'static str = names::TERMINALS_CLOSE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("terminals.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::TerminalsCloseParams;
    type Answer = nessa_product_values::shapes::EmptyResult;
    type Error = TerminalsCloseError;
}
pub struct TerminalsRename;
impl Method for TerminalsRename {
    const NAME: &'static str = names::TERMINALS_RENAME;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("terminals.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::TerminalsRenameParams;
    type Answer = nessa_product_values::shapes::EmptyResult;
    type Error = TerminalsRenameError;
}
pub struct TerminalsGetResumeSettings;
impl Method for TerminalsGetResumeSettings {
    const NAME: &'static str = names::TERMINALS_GET_RESUME_SETTINGS;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("terminals.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = shapes::TerminalResumeState;
    type Error = TerminalsGetResumeSettingsError;
}
pub struct TerminalsSetResumeSettings;
impl Method for TerminalsSetResumeSettings {
    const NAME: &'static str = names::TERMINALS_SET_RESUME_SETTINGS;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("terminals.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::TerminalsSetResumeSettingsParams;
    type Answer = shapes::TerminalResumeState;
    type Error = TerminalsSetResumeSettingsError;
}
pub struct TerminalsDeleteSaved;
impl Method for TerminalsDeleteSaved {
    const NAME: &'static str = names::TERMINALS_DELETE_SAVED;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("terminals.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::TerminalsDeleteSavedParams;
    type Answer = shapes::TerminalResumeState;
    type Error = TerminalsDeleteSavedError;
}
pub struct LocalPagesRequest;
impl Method for LocalPagesRequest {
    const NAME: &'static str = names::LOCAL_PAGES_REQUEST;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("terminals.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(40000));
    type Params = shapes::LocalPagesRequestParams;
    type Answer = shapes::LocalPagesRequestResult;
    type Error = LocalPagesRequestError;
}
pub struct LocalPagesRead;
impl Method for LocalPagesRead {
    const NAME: &'static str = names::LOCAL_PAGES_READ;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("terminals.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::LocalPagesReadParams;
    type Answer = shapes::LocalPagesReadResult;
    type Error = LocalPagesReadError;
}
pub struct WindowPublishBrowserPages;
impl Method for WindowPublishBrowserPages {
    const NAME: &'static str = names::WINDOW_PUBLISH_BROWSER_PAGES;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("window.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::WindowPublishBrowserPagesParams;
    type Answer = nessa_product_values::shapes::EmptyResult;
    type Error = WindowPublishBrowserPagesError;
}
pub struct BrowserPagesList;
impl Method for BrowserPagesList {
    const NAME: &'static str = names::BROWSER_PAGES_LIST;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("projects.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::BrowserPagesListParams;
    type Answer = shapes::BrowserPagesListResult;
    type Error = BrowserPagesListError;
}
pub struct BookmarksList;
impl Method for BookmarksList {
    const NAME: &'static str = names::BOOKMARKS_LIST;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("window.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::BookmarksListParams;
    type Answer = shapes::BookmarksListResult;
    type Error = BookmarksListError;
}
pub struct BookmarksFollow;
impl Method for BookmarksFollow {
    const NAME: &'static str = names::BOOKMARKS_FOLLOW;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("window.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::BookmarksFollowParams;
    type Answer = nessa_product_values::shapes::EmptyResult;
    type Error = BookmarksFollowError;
}
pub struct BookmarksChange;
impl Method for BookmarksChange {
    const NAME: &'static str = names::BOOKMARKS_CHANGE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("window.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::BookmarksChangeParams;
    type Answer = shapes::BookmarksChangeResult;
    type Error = BookmarksChangeError;
}
pub struct ServicesList;
impl Method for ServicesList {
    const NAME: &'static str = names::SERVICES_LIST;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("terminals.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ServicesListParams;
    type Answer = shapes::ServicesListResult;
    type Error = ServicesListError;
}
pub struct ServicesStart;
impl Method for ServicesStart {
    const NAME: &'static str = names::SERVICES_START;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("terminals.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ServicesStartParams;
    type Answer = shapes::ServicesStartResult;
    type Error = ServicesStartError;
}
pub struct ServicesStop;
impl Method for ServicesStop {
    const NAME: &'static str = names::SERVICES_STOP;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("terminals.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ServicesStopParams;
    type Answer = shapes::ServicesStopResult;
    type Error = ServicesStopError;
}
pub struct ServicesRemove;
impl Method for ServicesRemove {
    const NAME: &'static str = names::SERVICES_REMOVE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("terminals.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ServicesRemoveParams;
    type Answer = nessa_product_values::shapes::EmptyResult;
    type Error = ServicesRemoveError;
}
pub struct ServicesGetLog;
impl Method for ServicesGetLog {
    const NAME: &'static str = names::SERVICES_GET_LOG;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("terminals.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ServicesGetLogParams;
    type Answer = shapes::ServicesGetLogResult;
    type Error = ServicesGetLogError;
}
