use crate::shapes::{
    BookmarkStepKind, GatewayRuntimeStatus, LocalPageMethod, TabKind, TerminalResumeRulePart,
    WebhookNativeMutations, WebhookPendingOutcome, WebhookRefusal, WorkspaceActionKind,
    WorkspaceAnswerOutcome, WorkspaceArrangeKind, WorkspaceArrangement, WorkspaceOpenPlace,
    WorkspacePaneKind, WorkspaceShowing, WorkspaceView,
};

impl GatewayRuntimeStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Ready => "ready",
            Self::Starting => "starting",
            Self::Unavailable => "unavailable",
            Self::Error => "error",
        }
    }
}
impl WebhookPendingOutcome {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Unposted => "unposted",
            Self::Response => "response",
        }
    }
}
impl WebhookNativeMutations {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Available => "available",
            Self::TemporarilyUnavailable => "temporarily-unavailable",
            Self::Stopped => "stopped",
        }
    }
}
impl WebhookRefusal {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::PreparationBusy => "preparation-busy",
            Self::PreparationUnavailable => "preparation-unavailable",
            Self::PreparationTimedOut => "preparation-timed-out",
            Self::DestinationRefused => "destination-refused",
            Self::AdmissionUnavailable => "admission-unavailable",
            Self::SourceUnavailable => "source-unavailable",
        }
    }
}
impl WorkspaceArrangement {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Columns => "columns",
            Self::Sidebar => "sidebar",
        }
    }
}
impl WorkspaceShowing {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Panes => "panes",
            Self::Agents => "agents",
            Self::Widget => "widget",
        }
    }
}
impl WorkspacePaneKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Session => "session",
            Self::Draft => "draft",
            Self::Widget => "widget",
            Self::Terminal => "terminal",
            Self::Plugin => "plugin",
        }
    }
}
impl WorkspaceActionKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Sidebar => "sidebar",
            Self::SessionList => "session_list",
            Self::Panel => "panel",
            Self::PanelTab => "panel_tab",
            Self::Show => "show",
            Self::OpenSession => "open_session",
            Self::FocusPane => "focus_pane",
            Self::ClosePane => "close_pane",
        }
    }
}
impl WorkspaceArrangeKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Sidebar => "sidebar",
            Self::SessionList => "session_list",
            Self::Panel => "panel",
            Self::PanelTab => "panel_tab",
            Self::Show => "show",
            Self::OpenSession => "open_session",
            Self::FocusPane => "focus_pane",
        }
    }
}
impl WorkspaceView {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Panes => "panes",
            Self::Agents => "agents",
        }
    }
}
impl WorkspaceOpenPlace {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Beside => "beside",
            Self::Right => "right",
            Self::Below => "below",
            Self::Here => "here",
        }
    }
}
impl WorkspaceAnswerOutcome {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Applied => "applied",
            Self::Unchanged => "unchanged",
            Self::Refused => "refused",
        }
    }
}
impl TerminalResumeRulePart {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Program => "program",
            Self::Folder => "folder",
            Self::Args => "args",
        }
    }
}
impl TabKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Page => "page",
            Self::Session => "session",
            Self::Artifact => "artifact",
            Self::View => "view",
            Self::Browser => "browser",
            Self::Terminal => "terminal",
            Self::Artifacts => "artifacts",
            Self::Sessions => "sessions",
            Self::NewSession => "newSession",
        }
    }
}
impl LocalPageMethod {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::GET => "GET",
            Self::HEAD => "HEAD",
            Self::POST => "POST",
            Self::PUT => "PUT",
            Self::PATCH => "PATCH",
            Self::DELETE => "DELETE",
            Self::OPTIONS => "OPTIONS",
        }
    }
}
impl BookmarkStepKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Add => "add",
            Self::Rename => "rename",
            Self::Move => "move",
            Self::Delete => "delete",
        }
    }
}
