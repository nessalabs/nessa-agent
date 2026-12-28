use super::app_session::{still_admits, still_reaches, Asked};
use super::socket::{failure, success};
use super::state::ProductRouteState;
use nessa_agent_ports::agent_execution::sessions::ArtifactId;
use nessa_auth::application::ports::AccessError;
use nessa_auth::{application::session::AppCallAsk, application::session::ScopedAppSession};
use nessa_browser_contracts::page::PageUrl;
use nessa_contract_desk::shapes::{
    TabErrorCode, TabKind, WindowOpenTabParams, WindowOpenTabResult,
};
use nessa_protocol::protocol::{OutgoingMessage, RequestFrame};
use nessa_session_view::domain::ConversationId;
use nessa_types::app_rights::{AppMethodRight, AppRightReach};
use nessa_types::hidden_text::hidden_character;
use serde::Deserialize;

pub(super) const TAB_OPEN: &str = "window.openTab";
pub const MAX_TAB_URL_BYTES: usize = 8_192;
pub const MAX_TAB_AT_BYTES: usize = 512;
pub const MAX_TAB_TITLE_CHARS: usize = 200;

const KINDS: [TabKind; 9] = [
    TabKind::Page,
    TabKind::Session,
    TabKind::Artifact,
    TabKind::View,
    TabKind::Browser,
    TabKind::Terminal,
    TabKind::Artifacts,
    TabKind::Sessions,
    TabKind::NewSession,
];

fn asks_for(kind: TabKind) -> &'static [AppCallAsk] {
    match kind {
        TabKind::Page | TabKind::Browser => &[AppCallAsk::WebPage],
        TabKind::Sessions | TabKind::NewSession => &[AppCallAsk::NamedChat],
        TabKind::Session
        | TabKind::Artifact
        | TabKind::View
        | TabKind::Terminal
        | TabKind::Artifacts => &[],
    }
}

async fn opens_tabs(
    state: &ProductRouteState,
    session: &ScopedAppSession,
) -> Result<bool, AccessError> {
    still_reaches(state, session, TAB_OPEN, AppRightReach::Own).await
}

pub(super) async fn asked(
    state: &ProductRouteState,
    session: &ScopedAppSession,
    frame: &RequestFrame,
    right: AppMethodRight,
    own_project: Option<&str>,
) -> Result<Asked, &'static str> {
    let invalid = TabErrorCode::InvalidRequest.as_str();
    let params = WindowOpenTabParams::deserialize(&frame.params).map_err(|_| invalid)?;
    let artifact = params
        .artifact_id
        .map(|artifact| ArtifactId::parse(&artifact))
        .transpose()
        .map_err(|_| invalid)?;
    let shows = match (params.at, params.title) {
        (None, None) => false,
        (Some(at), Some(title))
            if !at.is_empty() && at.len() <= MAX_TAB_AT_BYTES && tab_title(&title) =>
        {
            true
        }
        _ => return Err(invalid),
    };
    if shows != (params.kind == TabKind::View) {
        return Err(invalid);
    }
    let asks = match (params.kind, params.url, params.session_id, artifact) {
        (
            kind @ (TabKind::View
            | TabKind::Browser
            | TabKind::Terminal
            | TabKind::Artifacts
            | TabKind::Sessions
            | TabKind::NewSession),
            None,
            None,
            None,
        ) => asks_for(kind),
        (TabKind::Page, Some(url), None, None) if web_page(&url) => asks_for(TabKind::Page),
        (kind @ TabKind::Session, None, Some(chat), None)
        | (kind @ TabKind::Artifact, None, Some(chat), Some(_)) => {
            let chat = ConversationId::new(&chat).map_err(|_| invalid)?;
            if !matches!(opens_tabs(state, session).await, Ok(false))
                && in_project(state, &chat, own_project).await?
            {
                asks_for(kind)
            } else {
                &[AppCallAsk::OtherChat]
            }
        }
        _ => return Err(invalid),
    };
    Ok(Asked {
        reach: right.reach,
        asks: asks.to_vec(),
    })
}

fn tab_title(title: &str) -> bool {
    !title.is_empty()
        && title.trim() == title
        && title.chars().count() <= MAX_TAB_TITLE_CHARS
        && !title.chars().any(hidden_character)
}

fn web_page(url: &str) -> bool {
    url.len() <= MAX_TAB_URL_BYTES && PageUrl::parse(url).is_ok()
}

async fn in_project(
    state: &ProductRouteState,
    chat: &ConversationId,
    own_project: Option<&str>,
) -> Result<bool, &'static str> {
    let unavailable = TabErrorCode::Busy.as_str();
    let own = own_project.ok_or(unavailable)?;
    let service = state.conversation.service.as_ref().ok_or(unavailable)?;
    let project = service.channel_id_of(chat).await.map_err(|_| unavailable)?;
    Ok(project.is_some_and(|project| project.as_str() == own))
}

pub(super) async fn answer(
    state: &ProductRouteState,
    session: &ScopedAppSession,
    id: &str,
) -> OutgoingMessage {
    let mut opens = Vec::new();
    for kind in KINDS {
        match still_admits(state, session, TAB_OPEN, AppRightReach::Own, asks_for(kind)).await {
            Ok(true) => opens.push(kind),
            Ok(false) => {}
            Err(_) => return failure(id, TabErrorCode::Busy.as_str()),
        }
    }
    success(id, &WindowOpenTabResult { opens })
}

pub(super) async fn refusal(
    state: &ProductRouteState,
    session: &ScopedAppSession,
    asks: &[AppCallAsk],
) -> &'static str {
    match opens_tabs(state, session).await {
        Ok(false) => TabErrorCode::PluginTabsOff,
        Ok(true) if asks.contains(&AppCallAsk::OtherChat) => TabErrorCode::PluginTabNotItsOwn,
        Ok(true) => TabErrorCode::NotAllowed,
        Err(_) => TabErrorCode::Busy,
    }
    .as_str()
}
