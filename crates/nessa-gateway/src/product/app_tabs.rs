use super::app_session::still_reaches;
use super::socket::{failure, success};
use super::state::ProductRouteState;
use nessa_auth::application::session::{AppCallAsk, ScopedAppSession};
use nessa_protocol::conversation::domain::ConversationId;
use nessa_protocol::product::generated::{TabErrorCode, TabKind, TabOpenParams, TabOpenResult};
use nessa_protocol::protocol::{OutgoingMessage, RequestFrame};
use serde::Deserialize;
use url::Url;

pub(super) const TAB_OPEN: &str = "tab.open";

fn ask_for(kind: TabKind) -> AppCallAsk {
    match kind {
        TabKind::Page => AppCallAsk::WebPage,
        TabKind::Chat => AppCallAsk::OwnProject,
    }
}

pub(super) async fn asks(
    state: &ProductRouteState,
    frame: &RequestFrame,
    own_project: Option<&str>,
) -> Result<Vec<AppCallAsk>, &'static str> {
    let invalid = TabErrorCode::InvalidRequest.as_str();
    let params = TabOpenParams::deserialize(&frame.params).map_err(|_| invalid)?;
    match (params.kind, params.url, params.conversation_id) {
        (TabKind::Page, Some(url), None) if web_page(&url) => Ok(vec![ask_for(TabKind::Page)]),
        (TabKind::Chat, None, Some(chat)) => {
            let chat = ConversationId::new(&chat).map_err(|_| invalid)?;
            Ok(vec![if in_project(state, &chat, own_project).await? {
                ask_for(TabKind::Chat)
            } else {
                AppCallAsk::OtherProject
            }])
        }
        _ => Err(invalid),
    }
}

fn web_page(url: &str) -> bool {
    url.len() <= 8_192
        && Url::parse(url).is_ok_and(|page| {
            matches!(page.scheme(), "https" | "http")
                && page.username().is_empty()
                && page.password().is_none()
        })
}

async fn in_project(
    state: &ProductRouteState,
    chat: &ConversationId,
    own_project: Option<&str>,
) -> Result<bool, &'static str> {
    let unavailable = TabErrorCode::TemporarilyUnavailable.as_str();
    let own = own_project.ok_or(unavailable)?;
    let service = state.conversation.service.as_ref().ok_or(unavailable)?;
    let project = service.channel_id_of(chat).await.map_err(|_| unavailable)?;
    Ok(project.is_some_and(|project| project.as_str() == own))
}

pub(super) async fn answer(
    state: &ProductRouteState,
    session: &ScopedAppSession,
    id: &str,
    own_project: Option<&str>,
) -> OutgoingMessage {
    let mut opens = Vec::new();
    for kind in [TabKind::Page, TabKind::Chat] {
        if kind == TabKind::Chat && own_project.is_none() {
            continue;
        }
        match still_reaches(state, session, TAB_OPEN, &[ask_for(kind)]).await {
            Ok(true) => opens.push(kind),
            Ok(false) => {}
            Err(_) => return failure(id, TabErrorCode::TemporarilyUnavailable.as_str()),
        }
    }
    success(id, &TabOpenResult { opens })
}

pub(super) async fn refusal(
    state: &ProductRouteState,
    session: &ScopedAppSession,
    asks: &[AppCallAsk],
) -> &'static str {
    match still_reaches(state, session, TAB_OPEN, &[]).await {
        Ok(false) => TabErrorCode::AppTabsOff,
        Ok(true) if asks.contains(&AppCallAsk::OtherProject) => TabErrorCode::AppTabNotItsOwn,
        Ok(true) => TabErrorCode::Forbidden,
        Err(_) => TabErrorCode::TemporarilyUnavailable,
    }
    .as_str()
}
