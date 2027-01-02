use nessa_conversation_core::decision_helper::ScreeningVerdictKind;
use serde::Deserialize;

use super::owner_ask::{supplied, supplied_word, word};

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) enum Verdict {
    Surface,
    Return,
    Answer,
}

impl Verdict {
    pub(super) const fn kind(self) -> ScreeningVerdictKind {
        match self {
            Self::Surface => ScreeningVerdictKind::Surface,
            Self::Return => ScreeningVerdictKind::Return,
            Self::Answer => ScreeningVerdictKind::Answer,
        }
    }
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) enum Stakes {
    Low,
    Medium,
    High,
}

impl Stakes {
    pub(super) const fn name(self) -> &'static str {
        match self {
            Self::Low => "low",
            Self::Medium => "medium",
            Self::High => "high",
        }
    }
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) enum NotesAction {
    List,
    Upsert,
    Delete,
}

impl NotesAction {
    pub(super) const fn name(self) -> &'static str {
        match self {
            Self::List => "list",
            Self::Upsert => "upsert",
            Self::Delete => "delete",
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct Prediction {
    pub(super) option: u8,
    #[serde(default, deserialize_with = "supplied")]
    pub(super) confidence: Option<f64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct Screen {
    pub(super) ask_id: String,
    #[serde(deserialize_with = "word")]
    pub(super) verdict: Verdict,
    #[serde(default, deserialize_with = "supplied_word")]
    pub(super) stakes: Option<Stakes>,
    #[serde(default, deserialize_with = "supplied")]
    pub(super) why_you: Option<String>,
    #[serde(default, deserialize_with = "supplied")]
    pub(super) return_reason: Option<String>,
    #[serde(default, deserialize_with = "supplied")]
    pub(super) choice: Option<u8>,
    #[serde(default, deserialize_with = "supplied")]
    pub(super) answer_reason: Option<String>,
    #[serde(default, deserialize_with = "supplied")]
    pub(super) prediction: Option<Prediction>,
    #[serde(default, deserialize_with = "supplied")]
    pub(super) note: Option<String>,
    #[serde(default, deserialize_with = "supplied")]
    pub(super) cited_rule_ids: Option<Vec<String>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct ReadContext {
    #[serde(default, deserialize_with = "supplied")]
    pub(super) asking_conversation_id: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct ReadChat {
    pub(super) conversation_id: String,
    #[serde(default, deserialize_with = "supplied")]
    pub(super) limit: Option<usize>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct ListArtifacts {
    #[serde(default, deserialize_with = "supplied")]
    pub(super) conversation_id: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct ReadArtifact {
    pub(super) conversation_id: String,
    pub(super) artifact_id: String,
    #[serde(default, deserialize_with = "supplied")]
    pub(super) version: Option<u32>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct EditNotes {
    #[serde(deserialize_with = "word")]
    pub(super) action: NotesAction,
    #[serde(default, deserialize_with = "supplied")]
    pub(super) note_id: Option<String>,
    #[serde(default, deserialize_with = "supplied")]
    pub(super) text: Option<String>,
    #[serde(default, deserialize_with = "supplied")]
    pub(super) source: Option<String>,
    #[serde(default, deserialize_with = "supplied")]
    pub(super) topic: Option<String>,
    #[serde(default, deserialize_with = "supplied")]
    pub(super) source_ask_id: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct ProposeRule {
    pub(super) text: String,
    #[serde(default, deserialize_with = "supplied")]
    pub(super) rule_id: Option<String>,
    #[serde(default, deserialize_with = "supplied")]
    pub(super) base_rev: Option<u64>,
    #[serde(default, deserialize_with = "supplied")]
    pub(super) ask_id: Option<String>,
    #[serde(default, deserialize_with = "supplied")]
    pub(super) label: Option<String>,
}
