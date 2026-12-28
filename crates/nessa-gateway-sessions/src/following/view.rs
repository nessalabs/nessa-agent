use super::{
    not_admitted, trying::Patience, visible_route::follow_visible_route, FollowDoor, LiveRoute,
};
use async_trait::async_trait;
use nessa_agent_ports::agent_execution::sessions::{ChangeWatchState, CommittedChangeWatch};
use nessa_auth_ports::application::session::AuthenticatedSession;
use nessa_contract_sessions::{methods::names::SESSIONS_FOLLOW_VIEW, shapes::SessionViewFollowed};
use nessa_conversation::application::{
    error_code, ConversationCaller, ConversationError, ConversationService,
    GrantedConversationRead, ReadOpening, WatchRecords, WindowFocus,
};
use nessa_gateway_follows::{Followed, GatewayName, NotRead, Place, Read, Refusal, Then, Woken};
use nessa_gateway_frame::follows::Admitted;
use nessa_gateway_frame::FollowCheck;
use nessa_product_values::shapes::{SessionErrorCode, SessionViewCursor};
use nessa_product_values::SharedRefusal;
use nessa_session_view::domain::ConversationId;
use serde_json::Value;
use std::sync::Arc;
use tokio::sync::watch;

pub type Viewer = Admitted<Option<GrantedConversationRead>>;

pub(super) struct ViewCheck {
    pub door: Arc<dyn FollowDoor>,
    pub service: Option<Arc<ConversationService>>,
    pub conversation: ConversationId,
}

#[async_trait]
impl FollowCheck for ViewCheck {
    type Proof = Option<GrantedConversationRead>;

    async fn check(
        &self,
        session: &AuthenticatedSession,
    ) -> Result<Option<GrantedConversationRead>, NotRead> {
        let granted = self
            .door
            .admit_conversation(session, &self.conversation)
            .await
            .map_err(not_admitted)?;
        if granted.is_none() {
            let service = service(self.service.as_ref())?;
            may_see(self.door.as_ref(), service, session, &self.conversation)
                .await
                .map_err(|error| not_read(&error))?;
        }
        Ok(granted)
    }
}

async fn may_see(
    door: &dyn FollowDoor,
    service: &ConversationService,
    session: &AuthenticatedSession,
    conversation: &ConversationId,
) -> Result<(), ConversationError> {
    if door.may_be_copied(session, conversation).await? {
        return Ok(());
    }
    let caller = ConversationCaller::signed_in(session, SESSIONS_FOLLOW_VIEW.to_owned());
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

pub(super) fn service(
    service: Option<&Arc<ConversationService>>,
) -> Result<&Arc<ConversationService>, NotRead> {
    let not_offered = || NotRead::Refused(refusal(SessionErrorCode::NotSupported));
    service.ok_or_else(not_offered)
}

pub(super) fn watched(
    watches: Option<&Arc<dyn WatchRecords>>,
    conversation: &ConversationId,
) -> Result<CommittedChangeWatch, NotRead> {
    watches
        .and_then(|watches| watches.watch(conversation).ok())
        .ok_or(NotRead::Again(Some(SharedRefusal::Unavailable.into())))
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

pub struct ChatView {
    door: Arc<dyn FollowDoor>,
    follow_name: Arc<GatewayName>,
    conversation: ConversationId,
    kept: Result<Kept, NotRead>,
    route: Option<watch::Sender<Option<LiveRoute>>>,
    got_to: HowFar,
    patience: Patience,
    shown: Option<Shown>,
}

impl ChatView {
    pub fn new(
        door: Arc<dyn FollowDoor>,
        service_opt: Option<&Arc<ConversationService>>,
        record_watches: Option<&Arc<dyn WatchRecords>>,
        follow_name: Arc<GatewayName>,
        conversation: ConversationId,
        focus: Option<&WindowFocus>,
    ) -> Self {
        let kept = kept(door.as_ref(), service_opt, record_watches, &conversation);
        let route = focus.and_then(|focus| route_while_visible(&door, &conversation, focus));
        Self {
            door,
            follow_name,
            kept,
            route,
            got_to: HowFar::default(),
            patience: Patience::default(),
            shown: None,
            conversation,
        }
    }

    fn told(&mut self, followed: SessionViewFollowed) -> Value {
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
        let now = self
            .door
            .admit_conversation(session, &self.conversation)
            .await
            .map_err(not_admitted)?;
        match now {
            Some(now) if granted.same_grant(&now) => Ok(()),
            Some(_) => Err(NotRead::Again(None)),
            None => Err(not_admitted(SessionErrorCode::SessionNotFound.as_str())),
        }
    }
}

fn kept(
    door: &dyn FollowDoor,
    service_opt: Option<&Arc<ConversationService>>,
    record_watches: Option<&Arc<dyn WatchRecords>>,
    conversation: &ConversationId,
) -> Result<Kept, NotRead> {
    let service = service(service_opt)?.clone();
    Ok(Kept {
        records: watched(record_watches, conversation)?,
        live: service.live_changes(conversation),
        shared: door.shared_chat_changes(),
        service,
    })
}

fn route_while_visible(
    door: &Arc<dyn FollowDoor>,
    conversation: &ConversationId,
    focus: &WindowFocus,
) -> Option<watch::Sender<Option<LiveRoute>>> {
    let changes = door.live_record_changes()?;
    let (sender, mut route) = watch::channel(None);
    let (door, conversation, focus) = (door.clone(), conversation.clone(), focus.clone());
    tokio::spawn(async move {
        if route.wait_for(Option::is_some).await.is_err() {
            return;
        }
        follow_visible_route(conversation, focus, route, changes, |selection| {
            door.hold_live_record(selection)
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
        let read = self
            .door
            .read_view(
                &kept.service,
                &viewer.session,
                &self.conversation,
                SESSIONS_FOLLOW_VIEW,
                ReadOpening::LiveOnly,
                viewer.proof.as_ref(),
            )
            .await;
        let (view, cursor, live_route, copied) = match read {
            Ok(read) => read,
            Err(error) => {
                return Err(self
                    .patience
                    .later(&error)
                    .unwrap_or_else(|| not_read(&error)))
            }
        };
        self.patience.over();
        if let Some(granted) = &viewer.proof {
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
        let told = self.told(SessionViewFollowed {
            cursor: SessionViewCursor {
                incarnation: self.follow_name.mark_history(&cursor.incarnation),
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
        SessionErrorCode::SessionNotFound
        | SessionErrorCode::SessionDeleted
        | SessionErrorCode::SessionUnreadable
        | SessionErrorCode::NotSupported
        | SessionErrorCode::SessionSetupChanged
        | SessionErrorCode::DeferredSourceChanged
        | SessionErrorCode::AgentUnsupported
        | SessionErrorCode::InvalidRequest => NotRead::Refused(refusal(code)),
        _ => NotRead::Again(Some(refusal(code))),
    }
}

fn refusal(code: SessionErrorCode) -> Refusal {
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
