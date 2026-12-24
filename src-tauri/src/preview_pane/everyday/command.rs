use serde::{Deserialize, Serialize};

use super::journal::{VisitRowWire, VisitWire};
use super::store::{DownloadWire, PermissionWire};
use crate::platform::TrackpadTap;

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum EverydayQuery {
    Downloads {
        key: String,
    },
    OpenDownload {
        key: String,
        id: String,
    },
    RevealDownload {
        key: String,
        id: String,
    },
    ClearDownload {
        key: String,
        #[serde(default)]
        id: Option<String>,
    },
    Permissions {
        key: String,
        origin: String,
    },
    Answer {
        key: String,
        request: String,
        answer: String,
    },
    Reset {
        key: String,
        origin: String,
    },
    Search {
        key: String,
        query: String,
    },
    Travel {
        key: String,
        direction: String,
    },
    Trail {
        key: String,
        direction: String,
    },
    Leap {
        key: String,
        direction: String,
        steps: usize,
        url: String,
    },
    HoldSwipes {
        key: String,
        held: bool,
    },
    Tap {
        key: String,
        tap: TrackpadTap,
    },
    ShowMenu {
        key: String,
    },
    HistoryList {
        #[serde(default)]
        query: String,
        #[serde(default)]
        before: Option<String>,
    },
    ForgetVisit {
        id: String,
    },
    ClearHistory,
}

#[derive(Serialize)]
pub struct TrailRowWire {
    pub url: String,
    pub title: String,
}

#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum EverydayAnswer {
    Downloads {
        rows: Vec<DownloadWire>,
    },
    Permissions {
        rows: Vec<PermissionWire>,
    },
    History {
        visits: Vec<VisitWire>,
        omitted: usize,
    },
    Travel {
        url: Option<String>,
    },
    Trail {
        rows: Vec<TrailRowWire>,
    },
    Visits {
        rows: Vec<VisitRowWire>,
        more: bool,
    },
    Ok,
    Refused {
        message: String,
    },
}

impl EverydayQuery {
    pub fn key(&self) -> Option<&str> {
        Some(match self {
            Self::Downloads { key }
            | Self::OpenDownload { key, .. }
            | Self::RevealDownload { key, .. }
            | Self::ClearDownload { key, .. }
            | Self::Permissions { key, .. }
            | Self::Answer { key, .. }
            | Self::Reset { key, .. }
            | Self::Search { key, .. }
            | Self::Travel { key, .. }
            | Self::Trail { key, .. }
            | Self::Leap { key, .. }
            | Self::HoldSwipes { key, .. }
            | Self::Tap { key, .. }
            | Self::ShowMenu { key } => key,
            Self::HistoryList { .. } | Self::ForgetVisit { .. } | Self::ClearHistory => {
                return None
            }
        })
    }
}

impl EverydayAnswer {
    pub fn refused(message: impl Into<String>) -> Self {
        Self::Refused {
            message: message.into(),
        }
    }
}
