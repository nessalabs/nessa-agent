//! Generated from protocol/product/manifest.json, method-facts.json and v1.json. Do not edit.
use std::time::Duration;

use serde_json::{json, Value};

use crate::ErrorCode;

/// How long the gateway may work on a call to a method that names no limit.
pub const ORDINARY_TIME_LIMIT: Duration = Duration::from_millis(25000);

/// How much longer than the gateway a client waits, for the way there and back.
pub const TRAVEL_TIME: Duration = Duration::from_millis(5000);

/// An admission lane: the capacity a method waits in on the gateway. Each has
/// its own, so a burst of one kind of request never takes another lane's place.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ProductLane {
    /// The `requests` lane.
    Requests,
    /// The `controls` lane.
    Controls,
    /// The `recordReads` lane.
    RecordReads,
    /// The `appCalls` lane.
    AppCalls,
    /// The `deletions` lane.
    Deletions,
    /// The `uploadBegins` lane.
    UploadBegins,
    /// The `artifactReads` lane.
    ArtifactReads,
    /// The `changeReads` lane.
    ChangeReads,
}

impl ProductLane {
    /// Every lane, in manifest order.
    pub const ALL: &'static [Self] = &[
        Self::Requests,
        Self::Controls,
        Self::RecordReads,
        Self::AppCalls,
        Self::Deletions,
        Self::UploadBegins,
        Self::ArtifactReads,
        Self::ChangeReads,
    ];

    /// The lane's manifest spelling.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Requests => "requests",
            Self::Controls => "controls",
            Self::RecordReads => "recordReads",
            Self::AppCalls => "appCalls",
            Self::Deletions => "deletions",
            Self::UploadBegins => "uploadBegins",
            Self::ArtifactReads => "artifactReads",
            Self::ChangeReads => "changeReads",
        }
    }
}

/// Why any method may be refused, whatever it does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SharedRefusal {
    /// The params are not what the method takes.
    InvalidRequest,
    /// The caller may not do this.
    NotAllowed,
    /// The caller's sign-in is missing or over.
    NotSignedIn,
    /// The answer is larger than one call may carry.
    TooLarge,
    /// The gateway is doing as much as it can. Try again later.
    Busy,
    /// Something the method needs did not answer. Try again later.
    Unavailable,
    /// This gateway does not offer the method.
    NotSupported,
    /// The thing changed since the revision the caller named. Read it again.
    RevisionMoved {
        /// The revision there is now.
        revision: u64,
    },
    /// The request id was used before, with other params.
    RequestReused,
}

impl SharedRefusal {
    /// Every code a shared refusal is spelled with, in manifest order.
    pub const CODES: &'static [&'static str] = &[
        "invalid_request",
        "forbidden",
        "unauthorized",
        "response_too_large",
        "temporarily_unavailable",
        "unknown_method",
        "revision_conflict",
        "request_reused",
    ];

    /// The refusal a code spells, when the code alone says all of it.
    pub fn from_code(code: &str) -> Option<Self> {
        match code {
            "invalid_request" => Some(Self::InvalidRequest),
            "forbidden" => Some(Self::NotAllowed),
            "unauthorized" => Some(Self::NotSignedIn),
            "response_too_large" => Some(Self::TooLarge),
            "temporarily_unavailable" => Some(Self::Unavailable),
            "unknown_method" => Some(Self::NotSupported),
            "request_reused" => Some(Self::RequestReused),
            _ => None,
        }
    }
}

impl ErrorCode for SharedRefusal {
    fn code(&self) -> &'static str {
        match self {
            Self::InvalidRequest => "invalid_request",
            Self::NotAllowed => "forbidden",
            Self::NotSignedIn => "unauthorized",
            Self::TooLarge => "response_too_large",
            Self::Busy => "temporarily_unavailable",
            Self::Unavailable => "temporarily_unavailable",
            Self::NotSupported => "unknown_method",
            Self::RevisionMoved { .. } => "revision_conflict",
            Self::RequestReused => "request_reused",
        }
    }

    fn details(&self) -> Option<Value> {
        match self {
            Self::RevisionMoved { revision } => Some(json!({ "revision": revision })),
            _ => None,
        }
    }
}
