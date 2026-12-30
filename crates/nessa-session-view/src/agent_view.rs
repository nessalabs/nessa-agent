use nessa_types::view_action::is_view_action_id;
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;
use std::collections::HashSet;

pub const VIEW_TOOL: &str = "show_view";
pub const MAX_VIEW_LINE_CHARS: usize = 120;
pub const MAX_VIEW_TEXT_CHARS: usize = 4_000;
pub const MAX_VIEW_ANSWER_CHARS: usize = 400;
pub const MAX_VIEW_FALLBACK_CHARS: usize = 400;
pub const MAX_VIEW_LABEL_CHARS: usize = 24;
pub const MAX_VIEW_ACTIONS: usize = 3;
pub const KEY_READY: &str = "ready";
pub const KEY_NOT_NOW: &str = "not_now";

fn supplied<'de, D, T>(deserializer: D) -> Result<Option<T>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    T::deserialize(deserializer).map(Some)
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ViewAction {
    pub id: String,
    pub label: String,
    pub answer: String,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct MessageDraft {
    pub to: String,
    #[serde(
        default,
        deserialize_with = "supplied",
        skip_serializing_if = "Option::is_none"
    )]
    pub subject: Option<String>,
    pub text: String,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct KeyAsk {
    pub name: String,
    pub service: String,
    pub why: String,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ViewKind {
    Message,
    Key,
}

impl ViewKind {
    pub const ALL: [Self; 2] = [Self::Message, Self::Key];
    pub const SHOWN_BY_AGENTS: [Self; 1] = [Self::Message];

    pub fn name(self) -> &'static str {
        match self {
            Self::Message => "message",
            Self::Key => "key",
        }
    }
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ViewContent {
    pub kind: ViewKind,
    #[serde(
        default,
        deserialize_with = "supplied",
        skip_serializing_if = "Option::is_none"
    )]
    pub message: Option<MessageDraft>,
    #[serde(
        default,
        deserialize_with = "supplied",
        skip_serializing_if = "Option::is_none"
    )]
    pub key: Option<KeyAsk>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub actions: Vec<ViewAction>,
    pub fallback: String,
}

impl ViewContent {
    pub fn action(&self, id: &str) -> Option<&ViewAction> {
        self.actions.iter().find(|action| action.id == id)
    }
}

#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ViewState {
    Open,
    Answered,
    Ended,
}

#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ConversationAgentView {
    pub view_id: String,
    pub version: String,
    pub state: ViewState,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pressed: Option<String>,
    #[serde(flatten)]
    pub content: ViewContent,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversationViewPress {
    pub view_id: String,
    pub version: String,
    pub action: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ViewRefusal {
    InvalidRequest,
    Kind,
    Text,
    Action,
    Fallback,
}

impl ViewRefusal {
    pub fn code(self) -> &'static str {
        match self {
            Self::InvalidRequest => "invalid_request",
            Self::Kind => "view_kind",
            Self::Text => "view_text",
            Self::Action => "view_action",
            Self::Fallback => "view_fallback",
        }
    }
}

fn line(text: &str, most: usize) -> Option<String> {
    let text = text.trim();
    (!text.is_empty() && text.chars().count() <= most && !text.chars().any(char::is_control))
        .then(|| text.to_owned())
}

fn paragraphs(text: &str, most: usize) -> Option<String> {
    let text = text.trim();
    (!text.is_empty()
        && text.chars().count() <= most
        && !text
            .chars()
            .any(|character| character.is_control() && !matches!(character, '\n' | '\t')))
    .then(|| text.to_owned())
}

fn draft(draft: MessageDraft) -> Option<MessageDraft> {
    Some(MessageDraft {
        to: line(&draft.to, MAX_VIEW_LINE_CHARS)?,
        subject: match draft.subject {
            Some(subject) => Some(line(&subject, MAX_VIEW_LINE_CHARS)?),
            None => None,
        },
        text: paragraphs(&draft.text, MAX_VIEW_TEXT_CHARS)?,
    })
}

fn key_ask(ask: KeyAsk) -> Option<KeyAsk> {
    Some(KeyAsk {
        name: line(&ask.name, MAX_VIEW_LINE_CHARS)?,
        service: line(&ask.service, MAX_VIEW_LINE_CHARS)?,
        why: line(&ask.why, MAX_VIEW_LINE_CHARS)?,
    })
}

pub fn asking_for_key(ask: KeyAsk) -> Result<ViewContent, ViewRefusal> {
    let KeyAsk { name, service, why } = key_ask(ask).ok_or(ViewRefusal::Text)?;
    let button = |id: &str, label: &str, answer: String| ViewAction {
        id: id.to_owned(),
        label: label.to_owned(),
        answer,
    };
    Ok(ViewContent {
        kind: ViewKind::Key,
        message: None,
        actions: vec![
            button(
                KEY_READY,
                "It is ready",
                format!("${name} is ready. Run commands that need it with run_with_secrets."),
            ),
            button(
                KEY_NOT_NOW,
                "Not now",
                format!("Not now. Go on without ${name} as far as you can."),
            ),
        ],
        fallback: format!("This chat needs {name}, a key from {service}: {why}"),
        key: Some(KeyAsk { name, service, why }),
    })
}

pub fn checked(content: Value) -> Result<ViewContent, ViewRefusal> {
    let named = content
        .get("kind")
        .and_then(Value::as_str)
        .ok_or(ViewRefusal::InvalidRequest)?;
    if !ViewKind::ALL.iter().any(|kind| kind.name() == named) {
        return Err(ViewRefusal::Kind);
    }
    let content: ViewContent =
        serde_json::from_value(content).map_err(|_| ViewRefusal::InvalidRequest)?;
    let (message, key) = match (content.kind, content.message, content.key) {
        (ViewKind::Message, Some(message), None) => {
            (Some(draft(message).ok_or(ViewRefusal::Text)?), None)
        }
        (ViewKind::Key, None, Some(key)) => (None, Some(key_ask(key).ok_or(ViewRefusal::Text)?)),
        _ => return Err(ViewRefusal::InvalidRequest),
    };
    if content.actions.len() > MAX_VIEW_ACTIONS {
        return Err(ViewRefusal::Action);
    }
    let mut ids = HashSet::new();
    let actions = content
        .actions
        .into_iter()
        .map(|action| {
            (is_view_action_id(&action.id) && ids.insert(action.id.clone())).then_some(())?;
            Some(ViewAction {
                label: line(&action.label, MAX_VIEW_LABEL_CHARS)?,
                answer: line(&action.answer, MAX_VIEW_ANSWER_CHARS)?,
                id: action.id,
            })
        })
        .collect::<Option<Vec<_>>>()
        .ok_or(ViewRefusal::Action)?;
    Ok(ViewContent {
        kind: content.kind,
        message,
        key,
        actions,
        fallback: line(&content.fallback, MAX_VIEW_FALLBACK_CHARS).ok_or(ViewRefusal::Fallback)?,
    })
}

#[cfg(test)]
#[path = "../tests/agent_view.rs"]
mod tests;
