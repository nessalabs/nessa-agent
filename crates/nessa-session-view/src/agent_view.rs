use crate::flight::{flight, Flight};
use crate::weather::{weather, Weather};
use nessa_conversation_core::project_tools::ProjectTool;
use nessa_types::view_action::is_view_action_id;
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;
use std::collections::HashSet;

pub const VIEW_TOOL: &str = "show_view";
pub const TIMER_TOOL: &str = "set_timer";
pub const FIGURE_TOOL: &str = "show_number";
pub const MAX_VIEW_LINE_CHARS: usize = 120;
pub const MAX_VIEW_PLACE_CHARS: usize = 40;
pub const MAX_VIEW_TEXT_CHARS: usize = 4_000;
pub const MAX_VIEW_ANSWER_CHARS: usize = 400;
pub const MAX_VIEW_FALLBACK_CHARS: usize = 400;
pub const MAX_VIEW_LABEL_CHARS: usize = 24;
pub const MAX_VIEW_ACTIONS: usize = 3;
pub const MAX_TIMER_CLOCKS: usize = 16;
pub const MAX_TIMER_LABEL_CHARS: usize = 60;
pub const MAX_TIMER_SECONDS: u64 = 24 * 60 * 60;
pub const MAX_FIGURE_VALUE_CHARS: usize = 24;
pub const MAX_FIGURE_LINE_CHARS: usize = 60;
pub const MAX_PAGE_BYTES: u64 = 256 * 1024;
pub const PAGE_MEDIA_TYPE: &str = "text/html";
pub const MAX_REPOSITORY_CHARS: usize = 140;
pub const MAX_PULL_NUMBER: u64 = 9_007_199_254_740_991;
pub const CANCEL_MESSAGE: &str = "cancel";
pub const KEY_READY: &str = "ready";
pub const KEY_NOT_NOW: &str = "not_now";

pub fn is_page(media_type: &str) -> bool {
    let kind = media_type.split(';').next().unwrap_or_default();
    kind.trim().eq_ignore_ascii_case(PAGE_MEDIA_TYPE)
}

pub fn page_title(title: &str) -> Option<String> {
    line(title, MAX_TIMER_LABEL_CHARS)
}

pub(crate) fn supplied<'de, D, T>(deserializer: D) -> Result<Option<T>, D::Error>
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
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub sends: bool,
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
    pub address: Option<String>,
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
pub struct TimerFacts {
    pub label: String,
    pub seconds: u64,
}

#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ClockState {
    Running,
    Paused,
    Cancelled,
    Finished,
}

#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ViewClock {
    pub state: ClockState,
    pub revision: u32,
    pub length_ms: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ends_at_ms: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub left_ms: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub open_until_ms: Option<u64>,
}

#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TimerClock {
    pub view_id: String,
    pub clock: ViewClock,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct KeyAsk {
    pub name: String,
    pub service: String,
    pub why: String,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ToolsAsk {
    pub names: Vec<String>,
    pub why: String,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct FigureFacts {
    pub value: String,
    pub label: String,
    #[serde(
        default,
        deserialize_with = "supplied",
        skip_serializing_if = "Option::is_none"
    )]
    pub period: Option<String>,
    #[serde(
        default,
        deserialize_with = "supplied",
        skip_serializing_if = "Option::is_none"
    )]
    pub source: Option<String>,
}

impl FigureFacts {
    pub fn in_words(&self) -> String {
        let mut words = format!("{}: {}", self.label.trim(), self.value.trim());
        for more in [&self.period, &self.source].into_iter().flatten() {
            words.push_str(", ");
            words.push_str(more.trim());
        }
        words
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum PageHeight {
    Short,
    Medium,
    Tall,
}

impl PageHeight {
    pub const ALL: [&'static str; 3] = ["short", "medium", "tall"];
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PageFile {
    pub name: String,
    pub version: u32,
    pub digest: String,
    pub size: u64,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PageAsk {
    pub artifact_id: String,
    pub title: String,
    pub height: PageHeight,
    #[serde(
        default,
        deserialize_with = "supplied",
        skip_serializing_if = "Option::is_none"
    )]
    pub file: Option<PageFile>,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct PullAsk {
    pub repository: String,
    pub number: u64,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ViewKind {
    Message,
    Timer,
    Key,
    Page,
    Checks,
    Figure,
    Weather,
    Flight,
    Tools,
}

impl ViewKind {
    pub const ALL: [Self; 9] = [
        Self::Message,
        Self::Timer,
        Self::Key,
        Self::Page,
        Self::Checks,
        Self::Figure,
        Self::Weather,
        Self::Flight,
        Self::Tools,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Message => "message",
            Self::Timer => "timer",
            Self::Key => "key",
            Self::Page => "page",
            Self::Checks => "checks",
            Self::Figure => "figure",
            Self::Weather => "weather",
            Self::Flight => "flight",
            Self::Tools => "tools",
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
    pub timer: Option<TimerFacts>,
    #[serde(
        default,
        deserialize_with = "supplied",
        skip_serializing_if = "Option::is_none"
    )]
    pub key: Option<KeyAsk>,
    #[serde(
        default,
        deserialize_with = "supplied",
        skip_serializing_if = "Option::is_none"
    )]
    pub page: Option<PageAsk>,
    #[serde(
        default,
        deserialize_with = "supplied",
        skip_serializing_if = "Option::is_none"
    )]
    pub checks: Option<PullAsk>,
    #[serde(
        default,
        deserialize_with = "supplied",
        skip_serializing_if = "Option::is_none"
    )]
    pub figure: Option<FigureFacts>,
    #[serde(
        default,
        deserialize_with = "supplied",
        skip_serializing_if = "Option::is_none"
    )]
    pub weather: Option<Weather>,
    #[serde(
        default,
        deserialize_with = "supplied",
        skip_serializing_if = "Option::is_none"
    )]
    pub flight: Option<Flight>,
    #[serde(
        default,
        deserialize_with = "supplied",
        skip_serializing_if = "Option::is_none"
    )]
    pub tools: Option<ToolsAsk>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub actions: Vec<ViewAction>,
    pub fallback: String,
}

impl ViewContent {
    pub fn action(&self, id: &str) -> Option<&ViewAction> {
        self.actions.iter().find(|action| action.id == id)
    }

    pub fn may_show(&self, words: &str) -> bool {
        self.message.is_some() && paragraphs(words, MAX_VIEW_TEXT_CHARS).as_deref() == Some(words)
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
    #[serde(skip_serializing_if = "Option::is_none")]
    pub words: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub clock: Option<ViewClock>,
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

pub(crate) fn line(text: &str, most: usize) -> Option<String> {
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

fn is_whole(address: &str) -> bool {
    match address.strip_prefix('+') {
        Some(number) => {
            let digits = number.chars().filter(char::is_ascii_digit).count();
            (7..=15).contains(&digits)
                && number.chars().all(|each| {
                    each.is_ascii_digit() || matches!(each, ' ' | '-' | '.' | '(' | ')')
                })
        }
        None => {
            address.starts_with(|first: char| first.is_ascii_alphanumeric())
                && !address.contains(char::is_whitespace)
                && address
                    .split_once('@')
                    .is_some_and(|(_, place)| place.contains('.') && !place.contains('@'))
        }
    }
}

fn maybe(text: Option<String>) -> Option<Option<String>> {
    match text {
        Some(text) => line(&text, MAX_VIEW_LINE_CHARS).map(Some),
        None => Some(None),
    }
}

fn draft(draft: MessageDraft) -> Option<MessageDraft> {
    Some(MessageDraft {
        to: line(&draft.to, MAX_VIEW_LINE_CHARS)?,
        address: maybe(draft.address)?,
        subject: maybe(draft.subject)?,
        text: paragraphs(&draft.text, MAX_VIEW_TEXT_CHARS)?,
    })
}

fn length(timer: TimerFacts) -> Option<TimerFacts> {
    (1..=MAX_TIMER_SECONDS)
        .contains(&timer.seconds)
        .then_some(())?;
    Some(TimerFacts {
        label: line(&timer.label, MAX_TIMER_LABEL_CHARS)?,
        ..timer
    })
}

fn key_ask(ask: KeyAsk) -> Option<KeyAsk> {
    Some(KeyAsk {
        name: line(&ask.name, MAX_VIEW_LINE_CHARS)?,
        service: line(&ask.service, MAX_VIEW_LINE_CHARS)?,
        why: line(&ask.why, MAX_VIEW_LINE_CHARS)?,
    })
}

fn page_ask(page: PageAsk) -> Option<PageAsk> {
    Some(PageAsk {
        title: page_title(&page.title)?,
        ..page
    })
}

fn pull_ask(pull: PullAsk) -> Option<PullAsk> {
    (1..=MAX_PULL_NUMBER).contains(&pull.number).then_some(())?;
    Some(PullAsk {
        repository: line(&pull.repository, MAX_REPOSITORY_CHARS)?,
        ..pull
    })
}

fn figure(facts: FigureFacts) -> Option<FigureFacts> {
    let more = |text: Option<String>| match text {
        Some(text) => line(&text, MAX_FIGURE_LINE_CHARS).map(Some),
        None => Some(None),
    };
    Some(FigureFacts {
        value: line(&facts.value, MAX_FIGURE_VALUE_CHARS)?,
        label: line(&facts.label, MAX_FIGURE_LINE_CHARS)?,
        period: more(facts.period)?,
        source: more(facts.source)?,
    })
}

pub fn asking_for_key(ask: KeyAsk) -> Result<ViewContent, ViewRefusal> {
    let KeyAsk { name, service, why } = key_ask(ask).ok_or(ViewRefusal::Text)?;
    let button = |id: &str, label: &str, answer: String| ViewAction {
        id: id.to_owned(),
        label: label.to_owned(),
        answer,
        sends: false,
    };
    Ok(ViewContent {
        kind: ViewKind::Key,
        message: None,
        timer: None,
        page: None,
        checks: None,
        figure: None,
        weather: None,
        flight: None,
        tools: None,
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

fn tools_ask(ask: ToolsAsk) -> Option<ToolsAsk> {
    let mut seen = HashSet::new();
    let known = |name: &String| ProjectTool::parse(name).is_some();
    let all = ask
        .names
        .iter()
        .all(|name| known(name) && seen.insert(name));
    (all && !ask.names.is_empty()).then_some(())?;
    Some(ToolsAsk {
        why: line(&ask.why, MAX_VIEW_LINE_CHARS)?,
        ..ask
    })
}

pub fn suggesting_tools(tools: &[ProjectTool], why: &str) -> Result<ViewContent, ViewRefusal> {
    let names = tools.iter().map(|tool| tool.as_str().to_owned()).collect();
    let ask = ToolsAsk {
        names,
        why: why.to_owned(),
    };
    let ask = tools_ask(ask).ok_or(ViewRefusal::Text)?;
    Ok(ViewContent {
        kind: ViewKind::Tools,
        message: None,
        timer: None,
        key: None,
        page: None,
        checks: None,
        figure: None,
        weather: None,
        flight: None,
        actions: Vec::new(),
        fallback: format!("Tools for this project: {}", ask.why),
        tools: Some(ask),
    })
}

fn said<T>(given: Option<T>, read: impl FnOnce(T) -> Option<T>) -> Result<Option<T>, ViewRefusal> {
    given
        .map(|given| read(given).ok_or(ViewRefusal::Text))
        .transpose()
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
    let named = match content.kind {
        ViewKind::Message => content.message.is_some(),
        ViewKind::Timer => content.timer.is_some(),
        ViewKind::Key => content.key.is_some(),
        ViewKind::Page => content.page.is_some(),
        ViewKind::Checks => content.checks.is_some(),
        ViewKind::Figure => content.figure.is_some(),
        ViewKind::Weather => content.weather.is_some(),
        ViewKind::Flight => content.flight.is_some(),
        ViewKind::Tools => content.tools.is_some(),
    };
    let given = [
        content.message.is_some(),
        content.timer.is_some(),
        content.key.is_some(),
        content.page.is_some(),
        content.checks.is_some(),
        content.figure.is_some(),
        content.weather.is_some(),
        content.flight.is_some(),
        content.tools.is_some(),
    ];
    if !named || given.into_iter().filter(|given| *given).count() != 1 {
        return Err(ViewRefusal::InvalidRequest);
    }
    let message = said(content.message, draft)?;
    let timer = said(content.timer, length)?;
    let key = said(content.key, key_ask)?;
    let page = said(content.page, page_ask)?;
    let checks = said(content.checks, pull_ask)?;
    let figure = said(content.figure, figure)?;
    let weather = said(content.weather, weather)?;
    let flight = said(content.flight, flight)?;
    let tools = said(content.tools, tools_ask)?;
    let has_buttons = matches!(
        content.kind,
        ViewKind::Message | ViewKind::Key | ViewKind::Page
    );
    if !has_buttons && !content.actions.is_empty() {
        return Err(ViewRefusal::Action);
    }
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
                sends: action.sends,
            })
        })
        .collect::<Option<Vec<_>>>()
        .ok_or(ViewRefusal::Action)?;
    let can_send = message.as_ref().is_some_and(|message| {
        message.subject.is_none() && message.address.as_deref().is_some_and(is_whole)
    });
    match actions.iter().filter(|action| action.sends).count() {
        0 => {}
        1 if can_send => {}
        _ => return Err(ViewRefusal::Action),
    }
    Ok(ViewContent {
        kind: content.kind,
        message,
        timer,
        key,
        page,
        checks,
        figure,
        weather,
        flight,
        tools,
        actions,
        fallback: line(&content.fallback, MAX_VIEW_FALLBACK_CHARS).ok_or(ViewRefusal::Fallback)?,
    })
}

#[cfg(test)]
#[path = "../tests/agent_view.rs"]
mod tests;
