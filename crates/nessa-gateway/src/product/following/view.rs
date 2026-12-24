use super::{
    access::{not_admitted, patiently, request_turn},
    visible_route::follow_visible_route,
};
use crate::conversation::application::{
    error_code, ConversationError, ConversationService, GrantedConversationRead, ReadOpening,
    WindowFocus,
};
use crate::product::{
    conversation::{read_view, ReadView},
    read_access::admit_conversation,
    socket::admit_now,
    state::ProductRouteState,
};
use async_trait::async_trait;
use nessa_agent_ports::agent_execution::sessions::{ChangeWatchState, CommittedChangeWatch};
use nessa_auth::application::session::AuthenticatedSession;
use nessa_contract_sessions::shapes::ConversationViewFollowed;
use nessa_gateway_follows::{Access, Followed, NotRead, Place, Read, Refusal, Then, Woken};
use nessa_peer_gateways::infrastructure::PeerLiveRecordSelection;
use nessa_product_values::shapes::ConversationErrorCode;
use nessa_product_values::shapes::ConversationViewCursor;
use nessa_product_values::SharedRefusal;
use nessa_session_view::domain::ConversationId;
use serde_json::Value;
use std::sync::Arc;
use tokio::sync::watch;

pub(super) struct ViewAccess {
    pub state: ProductRouteState,
    pub session: AuthenticatedSession,
    pub conversation: ConversationId,
}

pub(in crate::product) struct Viewer {
    pub session: AuthenticatedSession,
    pub granted: Option<GrantedConversationRead>,
}

#[async_trait]
impl Access for ViewAccess {
    type Caller = Viewer;

    async fn admit(&self) -> Result<Viewer, NotRead> {
        let _turn = request_turn(&self.state).await?;
        let method = nessa_contract_sessions::methods::names::CONVERSATION_FOLLOW_VIEW;
        let session = admit_now(&self.state, &self.session, method)
            .await
            .map_err(not_admitted)?;
        let granted = admit_conversation(&self.state, &session, &self.conversation)
            .await
            .map_err(not_admitted)?;
        Ok(Viewer { session, granted })
    }
}

struct Kept {
    service: Arc<ConversationService>,
    records: CommittedChangeWatch,
    live: watch::Receiver<u64>,
    shared: Option<watch::Receiver<u64>>,
}

struct Shown {
    seen: Value,
    told: Value,
}

pub(in crate::product) struct ChatView {
    state: ProductRouteState,
    conversation: ConversationId,
    kept: Result<Kept, NotRead>,
    route: Option<watch::Sender<Option<PeerLiveRecordSelection>>>,
    got_to: Option<(String, u64)>,
    shown: Option<Shown>,
}

impl ChatView {
    pub(in crate::product) fn new(
        state: &ProductRouteState,
        conversation: ConversationId,
        focus: Option<&WindowFocus>,
    ) -> Self {
        Self {
            state: state.clone(),
            kept: kept(state, &conversation),
            route: focus.and_then(|focus| route_while_visible(state, &conversation, focus)),
            got_to: None,
            shown: None,
            conversation,
        }
    }

    fn told(&mut self, followed: ConversationViewFollowed) -> Value {
        let told = serde_json::to_value(followed).expect("a view is JSON");
        let seen = what_is_seen(&told);
        if self.shown.as_ref().is_none_or(|shown| shown.seen != seen) {
            self.shown = Some(Shown { seen, told });
        }
        let shown = self.shown.as_ref().expect("just kept");
        shown.told.clone()
    }

    async fn still_granted(
        &self,
        session: &AuthenticatedSession,
        granted: &GrantedConversationRead,
    ) -> Result<(), NotRead> {
        let now = admit_conversation(&self.state, session, &self.conversation)
            .await
            .map_err(not_admitted)?;
        if now.is_some_and(|now| granted.same_grant(&now)) {
            return Ok(());
        }
        Err(not_admitted(
            ConversationErrorCode::ConversationNotFound.as_str(),
        ))
    }
}

pub(super) fn watched(
    state: &ProductRouteState,
    conversation: &ConversationId,
) -> Result<CommittedChangeWatch, NotRead> {
    let watches = state.reads.record_watches.as_ref();
    watches
        .and_then(|watches| watches.watch(conversation).ok())
        .ok_or(NotRead::Again(Some(SharedRefusal::Unavailable.into())))
}

fn kept(state: &ProductRouteState, conversation: &ConversationId) -> Result<Kept, NotRead> {
    let not_offered =
        || NotRead::Refused(refusal(ConversationErrorCode::ConversationsNotConfigured));
    let service = state.conversation.service.clone().ok_or_else(not_offered)?;
    let peers = state.linking.peers.as_ref();
    Ok(Kept {
        records: watched(state, conversation)?,
        live: service.live_changes(conversation),
        shared: peers.map(|peers| peers.shared_chat_changes()),
        service,
    })
}

fn route_while_visible(
    state: &ProductRouteState,
    conversation: &ConversationId,
    focus: &WindowFocus,
) -> Option<watch::Sender<Option<PeerLiveRecordSelection>>> {
    let peers = state.linking.peers.clone()?;
    if !peers.live_records_enabled() {
        return None;
    }
    let (sender, mut route) = watch::channel(None);
    let (conversation, focus) = (conversation.clone(), focus.clone());
    tokio::spawn(async move {
        if route.wait_for(Option::is_some).await.is_err() {
            return;
        }
        let changes = peers.live_record_changes();
        follow_visible_route(conversation, focus, route, changes, |selection| {
            peers.hold_live_record(selection)
        })
        .await;
    });
    Some(sender)
}

#[async_trait]
impl Followed for ChatView {
    type Caller = Viewer;
    type Change = Value;

    async fn changed(&mut self) -> Woken {
        let Ok(kept) = &mut self.kept else {
            return Woken::Closed;
        };
        let shared = async {
            match &mut kept.shared {
                Some(shared) => shared.changed().await,
                None => std::future::pending().await,
            }
        };
        let changed = tokio::select! {
            records = kept.records.changed() => records == ChangeWatchState::Dirty,
            live = kept.live.changed() => live.is_ok(),
            shared = shared => shared.is_ok(),
        };
        if changed {
            Woken::Changed
        } else {
            Woken::Closed
        }
    }

    async fn read(&mut self, viewer: &Viewer, _: Option<&Place>) -> Result<Read<Value>, NotRead> {
        let kept = self.kept.as_ref().map_err(Clone::clone)?;
        let turn = request_turn(&self.state).await?;
        let read = patiently(|| {
            read_view(
                &self.state,
                &kept.service,
                &viewer.session,
                &self.conversation,
                nessa_contract_sessions::methods::names::CONVERSATION_FOLLOW_VIEW,
                ReadOpening::LiveOnly,
                viewer.granted.as_ref(),
            )
        });
        let ReadView {
            view,
            cursor,
            live_route,
        } = read.await.map_err(|error| not_read(&error))?;
        if let Some(granted) = &viewer.granted {
            self.still_granted(&viewer.session, granted).await?;
        }
        drop(turn);
        let cursor = cursor.ok_or_else(|| not_read(&ConversationError::Unavailable))?;
        if let Some(route) = &self.route {
            route.send_if_modified(|now| {
                let moved = *now != live_route;
                *now = live_route;
                moved
            });
        }
        let got_to = Some((cursor.incarnation.clone(), cursor.read_through));
        let further = self.got_to != got_to;
        self.got_to = got_to;
        let reads_on = view.transcript_state == "stale" && further;
        let told = self.told(ConversationViewFollowed {
            cursor: ConversationViewCursor {
                incarnation: cursor.incarnation,
                position: cursor.position.to_string(),
            },
            view,
        });
        let whole = Read::picture(told);
        Ok(if reads_on {
            Read {
                then: Then::ReadOn(None),
                ..whole
            }
        } else {
            whole
        })
    }
}

pub(super) fn not_read(error: &ConversationError) -> NotRead {
    let code = error_code(error);
    match code {
        ConversationErrorCode::ConversationNotFound
        | ConversationErrorCode::ConversationDeleted
        | ConversationErrorCode::ConversationStateUnreadable
        | ConversationErrorCode::ConversationsNotConfigured
        | ConversationErrorCode::InvalidRequest => NotRead::Refused(refusal(code)),
        _ => NotRead::Again(Some(refusal(code))),
    }
}

fn refusal(code: ConversationErrorCode) -> Refusal {
    Refusal {
        code: code.as_str(),
        details: None,
    }
}

fn what_is_seen(told: &Value) -> Value {
    let mut seen = told.clone();
    if let Some(view) = seen.get_mut("view").and_then(Value::as_object_mut) {
        view.remove("revision");
        view.remove("serverNowMs");
    }
    seen
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn spec_follow_034_the_same_view_is_told_once() {
        let first =
            json!({"cursor": 1, "view": {"revision": "a:1", "serverNowMs": 1, "messages": [1]}});
        let again =
            json!({"cursor": 1, "view": {"revision": "b:1", "serverNowMs": 9, "messages": [1]}});
        let changed =
            json!({"cursor": 1, "view": {"revision": "a:1", "serverNowMs": 1, "messages": [2]}});
        let further =
            json!({"cursor": 2, "view": {"revision": "a:1", "serverNowMs": 1, "messages": [1]}});
        assert_eq!(what_is_seen(&first), what_is_seen(&again));
        assert_ne!(what_is_seen(&first), what_is_seen(&changed));
        assert_ne!(what_is_seen(&first), what_is_seen(&further));
    }
}
