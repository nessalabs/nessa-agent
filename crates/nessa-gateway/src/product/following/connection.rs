use super::{
    access::{Also, SessionAccess},
    agents::Agents,
    artifact::OneArtifact,
    delivery::Deliveries,
    events::{ChatEvents, EventsAccess, MOST_EVENT_READERS},
    grants::Grants,
    issues::Issues,
    list::ConversationList,
    outlet::{SocketWriter, WRITE_TIMEOUT},
    view::{ChatView, ViewAccess},
};
use crate::conversation::application::WindowFocus;
use crate::product::{
    conversation::conversation_id,
    event_sequence::EventSequence,
    passive_read::deadlines::PASSIVE_READ_TIMEOUT,
    refusals::nothing_done,
    socket::{success, valid_product_request},
    state::{note_limit, ProductRouteState},
};
use nessa_agent_ports::agent_execution::sessions::ArtifactId;
use nessa_auth::application::session::AuthenticatedSession;
use nessa_contract_desk::shapes::FollowsStopParams;
use nessa_contract_machines::shapes::AgentsFollowParams;
use nessa_contract_people::shapes::GrantsFollowParams;
use nessa_contract_sessions::shapes::ConversationFollowEventsParams;
use nessa_contract_sessions::shapes::ConversationFollowListParams;
use nessa_contract_sessions::shapes::ConversationFollowViewParams;
use nessa_contract_work::shapes::{ArtifactFollowParams, IssueFollowParams};
use nessa_gateway_follows::{Access, Followed, Follows, GatewayName, Limits, NotOpened, Opening};
use nessa_product_values::{
    limits::{FOLLOW_ASK_AGAIN_MS, MAX_CONNECTION_FOLLOWS, MAX_CONNECTION_FOLLOW_READS},
    shapes::{EmptyResult, FollowErrorCode},
};
use nessa_product_values::{ErrorCode, SharedRefusal};
use nessa_protocol::protocol::{OutgoingMessage, RequestFrame};
use nessa_timer::clock;
use serde::de::DeserializeOwned;
use std::{sync::Arc, time::Duration};
use tokio::sync::Semaphore;

pub(crate) const MOST_ANSWERS_WAITING: usize = 4 * MAX_CONNECTION_FOLLOWS;

const LIMITS: Limits = Limits {
    follows: MAX_CONNECTION_FOLLOWS,
    reads_at_once: MAX_CONNECTION_FOLLOW_READS,
    read: PASSIVE_READ_TIMEOUT,
    write: WRITE_TIMEOUT,
    ask_again: Duration::from_millis(FOLLOW_ASK_AGAIN_MS),
};

pub(in crate::product) struct NoRoom;

pub(in crate::product) struct ConnectionFollows {
    follows: Follows<SocketWriter>,
    deliveries: Arc<Deliveries>,
    focus: Option<WindowFocus>,
    event_readers: Arc<Semaphore>,
}

impl ConnectionFollows {
    pub fn new(
        name: Arc<GatewayName>,
        sequence: Arc<EventSequence>,
        focus: Option<WindowFocus>,
    ) -> Self {
        let deliveries = Arc::new(Deliveries::new(sequence));
        Self {
            follows: Follows::new(SocketWriter::new(deliveries.clone()), name, LIMITS),
            deliveries,
            focus,
            event_readers: Arc::new(Semaphore::new(MOST_EVENT_READERS)),
        }
    }

    pub fn deliveries(&self) -> Arc<Deliveries> {
        self.deliveries.clone()
    }

    pub fn method(method: &str) -> bool {
        matches!(
            method,
            nessa_contract_machines::methods::names::AGENTS_FOLLOW
                | nessa_contract_work::methods::names::ARTIFACT_FOLLOW
                | nessa_contract_sessions::methods::names::CONVERSATION_FOLLOW_EVENTS
                | nessa_contract_sessions::methods::names::CONVERSATION_FOLLOW_LIST
                | nessa_contract_sessions::methods::names::CONVERSATION_FOLLOW_VIEW
                | nessa_contract_people::methods::names::GRANTS_FOLLOW
                | nessa_contract_work::methods::names::ISSUE_FOLLOW
                | nessa_contract_desk::methods::names::FOLLOWS_STOP
        )
    }

    pub fn answer(
        &mut self,
        state: &ProductRouteState,
        session: &AuthenticatedSession,
        frame: &RequestFrame,
    ) -> Result<(), NoRoom> {
        if self.deliveries.answers_waiting() >= MOST_ANSWERS_WAITING {
            note_limit("socket.follow_answers");
            return Err(NoRoom);
        }
        let answer = match self.handle(state, session, frame) {
            Ok(()) => success(&frame.id, &EmptyResult {}),
            Err(code) => nothing_done(&frame.id, code),
        };
        self.say(answer);
        Ok(())
    }

    fn say(&self, answer: OutgoingMessage) {
        self.deliveries.answer(answer, clock::now() + WRITE_TIMEOUT);
    }

    fn handle(
        &mut self,
        state: &ProductRouteState,
        session: &AuthenticatedSession,
        frame: &RequestFrame,
    ) -> Result<(), &'static str> {
        if !valid_product_request(frame) {
            return Err(SharedRefusal::InvalidRequest.code());
        }
        if frame.method == nessa_contract_desk::methods::names::FOLLOWS_STOP {
            let stop: FollowsStopParams = params(frame)?;
            self.follows.stop(&stop.follow_id);
            return Ok(());
        }
        let access = |method, also| SessionAccess {
            state: state.clone(),
            session: session.clone(),
            method,
            also,
        };
        if frame.method == nessa_contract_work::methods::names::ARTIFACT_FOLLOW {
            none_is_null(frame, &["conversationId"])?;
            let follow: ArtifactFollowParams = params(frame)?;
            let artifact = ArtifactId::parse(&follow.artifact_id)
                .map_err(|_| SharedRefusal::InvalidRequest.code())?;
            let chat = follow.conversation_id.as_deref().map(conversation_id);
            let chat = chat
                .transpose()
                .map_err(|_| SharedRefusal::InvalidRequest.code())?;
            let also = chat.clone().map_or(Also::OwnSession, Also::Chat);
            let source = OneArtifact::new(state, artifact, chat);
            let access = access(nessa_contract_work::methods::names::ARTIFACT_FOLLOW, also);
            return self.open(follow.follow_id, None, source, access);
        }
        if frame.method == nessa_contract_sessions::methods::names::CONVERSATION_FOLLOW_LIST {
            none_is_null(frame, &["after", "archived"])?;
            let follow: ConversationFollowListParams = params(frame)?;
            let archived = follow.archived.unwrap_or(false);
            let source = ConversationList::new(state, &follow.follow_id, archived);
            let access = access(
                nessa_contract_sessions::methods::names::CONVERSATION_FOLLOW_LIST,
                Also::Nothing,
            );
            return self.open(follow.follow_id, follow.after, source, access);
        }
        if frame.method == nessa_contract_sessions::methods::names::CONVERSATION_FOLLOW_VIEW {
            let follow: ConversationFollowViewParams = params(frame)?;
            let conversation = conversation_id(&follow.conversation_id)
                .map_err(|_| SharedRefusal::InvalidRequest.code())?;
            let source = ChatView::new(state, conversation.clone(), self.focus.as_ref());
            let access = ViewAccess {
                state: state.clone(),
                session: session.clone(),
                conversation,
            };
            return self.open(follow.follow_id, None, source, access);
        }
        if frame.method == nessa_contract_sessions::methods::names::CONVERSATION_FOLLOW_EVENTS {
            none_is_null(frame, &["after", "from", "kinds"])?;
            let follow: ConversationFollowEventsParams = params(frame)?;
            let conversation = conversation_id(&follow.conversation_id)
                .map_err(|_| SharedRefusal::InvalidRequest.code())?;
            let source = ChatEvents::new(state, conversation.clone(), &follow, &self.event_readers)
                .ok_or_else(|| SharedRefusal::InvalidRequest.code())?;
            let access = EventsAccess {
                state: state.clone(),
                session: session.clone(),
                conversation,
                follow_id: follow.follow_id.clone(),
            };
            return self.open(follow.follow_id, follow.after, source, access);
        }
        if frame.method == nessa_contract_people::methods::names::GRANTS_FOLLOW {
            none_is_null(frame, &["after"])?;
            let follow: GrantsFollowParams = params(frame)?;
            let access = access(
                nessa_contract_people::methods::names::GRANTS_FOLLOW,
                Also::Nothing,
            );
            return self.open(follow.follow_id, follow.after, Grants::new(state), access);
        }
        if frame.method == nessa_contract_work::methods::names::ISSUE_FOLLOW {
            none_is_null(frame, &["projectId", "owner", "after", "closedSince"])?;
            let follow: IssueFollowParams = params(frame)?;
            let source = Issues::new(state, session, &follow)
                .ok_or_else(|| SharedRefusal::InvalidRequest.code())?;
            let access = access(
                nessa_contract_work::methods::names::ISSUE_FOLLOW,
                Also::Board(Box::new(source.board())),
            );
            return self.open(follow.follow_id, follow.after, source, access);
        }
        let follow: AgentsFollowParams = params(frame)?;
        let access = access(
            nessa_contract_machines::methods::names::AGENTS_FOLLOW,
            Also::Nothing,
        );
        self.open(follow.follow_id, None, Agents::new(state), access)
    }

    fn open<S, A>(
        &mut self,
        follow_id: String,
        after: Option<String>,
        source: S,
        access: A,
    ) -> Result<(), &'static str>
    where
        S: Followed,
        A: Access<Caller = S::Caller>,
    {
        let opening = Opening {
            follow_id,
            after,
            source,
            access,
        };
        self.follows.open(opening).map_err(|refused| match refused {
            NotOpened::BadId => SharedRefusal::InvalidRequest.code(),
            NotOpened::TooMany => {
                note_limit("socket.follows");
                FollowErrorCode::FollowLimitReached.as_str()
            }
            NotOpened::Closed => SharedRefusal::Unavailable.code(),
        })
    }
}

impl Drop for ConnectionFollows {
    fn drop(&mut self) {
        self.deliveries.close();
    }
}

fn params<T: DeserializeOwned>(frame: &RequestFrame) -> Result<T, &'static str> {
    serde_json::from_value(frame.params.clone()).map_err(|_| SharedRefusal::InvalidRequest.code())
}

fn none_is_null(frame: &RequestFrame, options: &[&str]) -> Result<(), &'static str> {
    let is_null = |name: &&str| frame.params.get(*name).is_some_and(|sent| sent.is_null());
    if options.iter().any(is_null) {
        return Err(SharedRefusal::InvalidRequest.code());
    }
    Ok(())
}
