use crate::shapes::{
    BookmarkErrorCode, BrowserPageErrorCode, LocalPageErrorCode, PreviewErrorCode,
    ReferenceErrorCode, TabErrorCode, TerminalErrorCode, WindowErrorCode, WorkspaceCommandRefusal,
};
use nessa_product_values::ErrorCode;

impl ReferenceErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::NotFound => "not_found",
        }
    }
}
impl ErrorCode for ReferenceErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
impl WorkspaceCommandRefusal {
    pub fn as_str(self) -> &'static str {
        match self {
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
impl ErrorCode for WorkspaceCommandRefusal {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
impl WindowErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::SessionNotFound => "session_not_found",
            Self::WindowUnavailable => "window_unavailable",
            Self::WindowBusy => "window_busy",
            Self::WindowNotAnswering => "window_not_answering",
            Self::AuditUnavailable => "audit_unavailable",
        }
    }
}
impl ErrorCode for WindowErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
impl PreviewErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::PreviewUnavailable => "preview_unavailable",
            Self::PreviewServiceUnavailable => "preview_service_unavailable",
            Self::PreviewLimit => "preview_limit",
        }
    }
}
impl ErrorCode for PreviewErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
impl TerminalErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::InvalidRequest => "invalid_request",
            Self::Unavailable => "unavailable",
            Self::ProjectNotFound => "project_not_found",
            Self::SessionNotFound => "session_not_found",
            Self::TerminalFolderMissing => "terminal_folder_missing",
            Self::TerminalLimitReached => "terminal_limit_reached",
            Self::TerminalStartFailed => "terminal_start_failed",
            Self::TerminalNotFound => "terminal_not_found",
            Self::TerminalClosing => "terminal_closing",
            Self::TerminalResumeUnavailable => "terminal_resume_unavailable",
            Self::TerminalResumeRuleLimitReached => "terminal_resume_rule_limit_reached",
            Self::TerminalResumeRuleInvalid => "terminal_resume_rule_invalid",
        }
    }
}
impl ErrorCode for TerminalErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
impl TabErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::InvalidRequest => "invalid_request",
            Self::PluginTabsOff => "plugin_tabs_off",
            Self::PluginTabNotItsOwn => "plugin_tab_not_its_own",
            Self::NotAllowed => "not_allowed",
            Self::Busy => "busy",
        }
    }
}
impl ErrorCode for TabErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
impl LocalPageErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::ProjectNotFound => "project_not_found",
            Self::LocalPageUnreachable => "local_page_unreachable",
            Self::LocalPageTimeout => "local_page_timeout",
            Self::LocalPagePortRefused => "local_page_port_refused",
            Self::LocalPageAnswerGone => "local_page_answer_gone",
        }
    }
}
impl ErrorCode for LocalPageErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
impl BrowserPageErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::ProjectNotFound => "project_not_found",
        }
    }
}
impl ErrorCode for BrowserPageErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
impl BookmarkErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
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
impl ErrorCode for BookmarkErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
