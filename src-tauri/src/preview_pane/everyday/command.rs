//! The desktop's questions about everyday browsing, and the answers.

use serde::{Deserialize, Serialize};

use super::store::{DownloadWire, PermissionWire, VisitWire};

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
    Ok,
    Refused {
        message: String,
    },
}

impl EverydayQuery {
    pub fn key(&self) -> &str {
        match self {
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
        }
    }
}

impl EverydayAnswer {
    pub fn refused(message: impl Into<String>) -> Self {
        Self::Refused {
            message: message.into(),
        }
    }
}
