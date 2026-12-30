use crate::shapes::{
    ApprovalMode, ArtifactActorKind, ArtifactKind, ArtifactSourceKind, BudgetPeriod,
    ConnectionCloseReason, LiveFeedEnd, NativeHooksChoice, PageAccess, PageKind,
    ProductSurfaceKind, ReferenceKind,
};

impl ProductSurfaceKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Panel => "panel",
            Self::Web => "web",
            Self::Desktop => "desktop",
            Self::Cli => "cli",
        }
    }
}
impl ConnectionCloseReason {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::AuthenticationFailed => "authentication_failed",
            Self::CredentialRevoked => "credential_revoked",
            Self::CredentialExpired => "credential_expired",
            Self::AuthorizationLost => "authorization_lost",
            Self::ProtocolIncompatible => "protocol_incompatible",
            Self::HandshakeTimeout => "handshake_timeout",
            Self::TemporaryUnavailable => "temporary_unavailable",
            Self::GatewayRestarting => "gateway_restarting",
            Self::GatewayOverloaded => "gateway_overloaded",
            Self::ServerShutdown => "server_shutdown",
            Self::TransportInterrupted => "transport_interrupted",
            Self::GuestAway => "guest_away",
            Self::GuestRetry => "guest_retry",
            Self::GuestEnded => "guest_ended",
        }
    }
}
impl ConnectionCloseReason {
    pub fn web_socket_code(self) -> u16 {
        match self {
            Self::AuthenticationFailed => 4001,
            Self::CredentialRevoked => 4002,
            Self::CredentialExpired => 4003,
            Self::AuthorizationLost => 4004,
            Self::ProtocolIncompatible => 4005,
            Self::HandshakeTimeout => 4006,
            Self::TemporaryUnavailable => 4010,
            Self::GatewayRestarting => 1012,
            Self::GatewayOverloaded => 1013,
            Self::ServerShutdown => 1000,
            Self::TransportInterrupted => 1006,
            Self::GuestAway => 4011,
            Self::GuestRetry => 4012,
            Self::GuestEnded => 4013,
        }
    }
    pub fn retryable(self) -> bool {
        match self {
            Self::AuthenticationFailed => false,
            Self::CredentialRevoked => false,
            Self::CredentialExpired => false,
            Self::AuthorizationLost => false,
            Self::ProtocolIncompatible => false,
            Self::HandshakeTimeout => true,
            Self::TemporaryUnavailable => true,
            Self::GatewayRestarting => true,
            Self::GatewayOverloaded => true,
            Self::ServerShutdown => false,
            Self::TransportInterrupted => true,
            Self::GuestAway => true,
            Self::GuestRetry => true,
            Self::GuestEnded => false,
        }
    }
}
impl NativeHooksChoice {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::On => "on",
        }
    }
}
impl ArtifactSourceKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Lease => "lease",
            Self::Person => "person",
            Self::Plugin => "plugin",
        }
    }
}
impl ArtifactActorKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Person => "person",
            Self::Agent => "agent",
        }
    }
}
impl ArtifactKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Document => "document",
            Self::Page => "page",
            Self::Dashboard => "dashboard",
            Self::Text => "text",
            Self::Word => "word",
            Self::Spreadsheet => "spreadsheet",
            Self::Slides => "slides",
            Self::Pdf => "pdf",
            Self::Image => "image",
            Self::Video => "video",
            Self::Audio => "audio",
            Self::Code => "code",
            Self::Data => "data",
            Self::Archive => "archive",
            Self::Other => "other",
        }
    }
}
impl ReferenceKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Session => "session",
        }
    }
}
impl ApprovalMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Ask => "ask",
            Self::Auto => "auto",
            Self::Full => "full",
        }
    }
}
impl BudgetPeriod {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Day => "day",
            Self::Month => "month",
        }
    }
}
impl PageAccess {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Public => "public",
            Self::Link => "link",
            Self::Private => "private",
        }
    }
}
impl PageKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::App => "app",
            Self::Doc => "doc",
        }
    }
}
impl LiveFeedEnd {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Ended => "ended",
            Self::NotAllowed => "not_allowed",
            Self::NotFound => "not_found",
            Self::TooSlow => "too_slow",
            Self::Closing => "closing",
        }
    }
}
