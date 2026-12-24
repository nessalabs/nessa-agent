use super::{
    access::{not_admitted, request_turn, Patience},
    visible_route::follow_visible_route,
};
use crate::conversation::application::{
    error_code, ConversationError, ConversationService, GrantedConversationRead, ReadOpening,
    WindowFocus,
};
use crate::product::{
    conversation::{caller, read_view, ReadView},
    read_access::admit_conversation,
    shared_chat,
    socket::admit_now,
    state::ProductRouteState,
};
use async_trait::async_trait;
use nessa_agent_ports::agent_execution::sessions::{ChangeWatchState, CommittedChangeWatch};
use nessa_auth::application::session::AuthenticatedSession;
use nessa_contract_sessions::{
    methods::names::CONVERSATION_FOLLOW_VIEW, shapes::ConversationViewFollowed,
};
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
        let session = admit_now(&self.state, &self.session, CONVERSATION_FOLLOW_VIEW)
            .await
            .map_err(not_admitted)?;
        let granted = admit_conversation(&self.state, &session, &self.conversation)
            .await
            .map_err(not_admitted)?;
        if granted.is_none() {
            let service = service(&self.state)?;
            may_see(&self.state, service, &session, &self.conversation)
                .await
                .map_err(|error| not_read(&error))?;
        }
        Ok(Viewer { session, granted })
    }
}

async fn may_see(
    state: &ProductRouteState,
    service: &ConversationService,
    session: &AuthenticatedSession,
    conversation: &ConversationId,
) -> Result<(), ConversationError> {
    if shared_chat::may_be_copied(state, session, conversation).await? {
        return Ok(());
    }
    let caller = caller(session, CONVERSATION_FOLLOW_VIEW.to_owned());
    service.authorize_read(conversation, &caller).await
}

#[derive(Default)]
struct HowFar(Option<(String, u64)>);

impl HowFar {
    fn reads_on(&mut self, unfinished: bool, incarnation: &str, read_through: u64) -> bool {
        let now = Some((incarnation.to_owned(), read_through));
        let further = self.0 != now;
        self.0 = now;
        unfinished && further
    }
}

pub(super) fn service(state: &ProductRouteState) -> Result<&Arc<ConversationService>, NotRead> {
    let not_offered =
        || NotRead::Refused(refusal(ConversationErrorCode::ConversationsNotConfigured));
    state.conversation.service.as_ref().ok_or_else(not_offered)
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
    got_to: HowFar,
    patience: Patience,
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
            got_to: HowFar::default(),
            patience: Patience::default(),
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
        match now {
            Some(now) if granted.same_grant(&now) => Ok(()),
            Some(_) => Err(NotRead::Again(None)),
            None => Err(not_admitted(
                ConversationErrorCode::ConversationNotFound.as_str(),
            )),
        }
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
    let service = service(state)?.clone();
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
        let read = async {
            let _turn = request_turn(&self.state)
                .await
                .map_err(|_| ConversationError::Unavailable)?;
            read_view(
                &self.state,
                &kept.service,
                &viewer.session,
                &self.conversation,
                CONVERSATION_FOLLOW_VIEW,
                ReadOpening::LiveOnly,
                viewer.granted.as_ref(),
            )
            .await
        };
        let ReadView {
            view,
            cursor,
            live_route,
            copied,
        } = match read.await {
            Ok(read) => read,
            Err(error) => {
                return Err(self
                    .patience
                    .later(&error)
                    .unwrap_or_else(|| not_read(&error)))
            }
        };
        self.patience.over();
        if let Some(granted) = &viewer.granted {
            self.still_granted(&viewer.session, granted).await?;
        }
        let cursor = cursor.ok_or_else(|| not_read(&ConversationError::Unavailable))?;
        if let Some(route) = &self.route {
            route.send_if_modified(|now| {
                let moved = *now != live_route;
                *now = live_route;
                moved
            });
        }
        let unfinished = view.transcript_state == "stale" && !copied;
        let got_to = cursor.read_through;
        let reads_on = self
            .got_to
            .reads_on(unfinished, &cursor.incarnation, got_to);
        let told = self.told(ConversationViewFollowed {
            cursor: ConversationViewCursor {
                incarnation: self.state.follow_name.mark_history(&cursor.incarnation),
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
        | ConversationErrorCode::ConversationConfigurationChanged
        | ConversationErrorCode::DeferredSourceChanged
        | ConversationErrorCode::AgentUnsupported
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
    fn spec_follow_033_a_read_that_got_no_further_rests() {
        let mut got_to = HowFar::default();
        assert!(got_to.reads_on(true, "i", 256));
        assert!(got_to.reads_on(true, "i", 512));
        assert!(!got_to.reads_on(true, "i", 512));
        assert!(got_to.reads_on(true, "j", 512));
        assert!(!got_to.reads_on(false, "j", 1108));
    }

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
