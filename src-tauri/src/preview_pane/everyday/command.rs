use serde::{Deserialize, Serialize};

use super::journal::{VisitRowWire, VisitWire};
use super::store::{DownloadWire, PermissionWire};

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
    ShowMenu {
        key: String,
    },
    /// The History tab's rows; it has no page of its own, so no key.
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
    /// The page a query is about, or none for the profile's history.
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
