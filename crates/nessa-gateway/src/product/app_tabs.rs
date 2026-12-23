use super::app_session::{still_admits, still_reaches, Asked};
use super::socket::{failure, success};
use super::state::ProductRouteState;
use nessa_auth::application::ports::AccessError;
use nessa_auth::application::session::{AppCallAsk, ScopedAppSession};
use nessa_browser_contracts::page::PageUrl;
use nessa_protocol::conversation::domain::ConversationId;
use nessa_protocol::product::generated::{TabErrorCode, TabKind, TabOpenParams, TabOpenResult};
use nessa_protocol::protocol::{OutgoingMessage, RequestFrame};
use nessa_types::app_rights::{AppMethodRight, AppRightReach};
use serde::Deserialize;

pub(super) const TAB_OPEN: &str = "tab.open";
pub const MAX_TAB_URL_BYTES: usize = 8_192;

fn asks_for(kind: TabKind) -> &'static [AppCallAsk] {
    match kind {
        TabKind::Page => &[AppCallAsk::WebPage],
        TabKind::Chat => &[],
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
    let params = TabOpenParams::deserialize(&frame.params).map_err(|_| invalid)?;
    let asks = match (params.kind, params.url, params.conversation_id) {
        (TabKind::Page, Some(url), None) if web_page(&url) => asks_for(TabKind::Page),
        (TabKind::Chat, None, Some(chat)) => {
            let chat = ConversationId::new(&chat).map_err(|_| invalid)?;
            if !matches!(opens_tabs(state, session).await, Ok(false))
                && in_project(state, &chat, own_project).await?
            {
                asks_for(TabKind::Chat)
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

fn web_page(url: &str) -> bool {
    url.len() <= MAX_TAB_URL_BYTES && PageUrl::parse(url).is_ok()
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
) -> OutgoingMessage {
    let mut opens = Vec::new();
    for kind in [TabKind::Page, TabKind::Chat] {
        match still_admits(state, session, TAB_OPEN, AppRightReach::Own, asks_for(kind)).await {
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
    match opens_tabs(state, session).await {
        Ok(false) => TabErrorCode::AppTabsOff,
        Ok(true) if asks.contains(&AppCallAsk::OtherChat) => TabErrorCode::AppTabNotItsOwn,
        Ok(true) => TabErrorCode::Forbidden,
        Err(_) => TabErrorCode::TemporarilyUnavailable,
    }
    .as_str()
}
