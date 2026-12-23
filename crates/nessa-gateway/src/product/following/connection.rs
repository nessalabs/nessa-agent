use super::{
    access::{Also, SessionAccess},
    agents::Agents,
    artifact::OneArtifact,
    grants::Grants,
    issues::Issues,
    list::ConversationList,
    outlet::{SocketWriter, WRITE_TIMEOUT},
    view::{ChatView, ViewAccess},
};
use crate::conversation::application::WindowFocus;
use crate::product::{
    artifact_comments::artifact,
    conversation::conversation_id,
    passive_read::deadlines::PASSIVE_READ_TIMEOUT,
    refusals::nothing_done,
    socket::{success, valid_product_request},
    state::{note_limit, ProductRouteState},
    subscription::SubscriptionDeliveries,
};
use nessa_auth::application::session::AuthenticatedSession;
use nessa_gateway_follows::{Access, Followed, Follows, GatewayName, Limits, NotOpened, Opening};
use nessa_product_values::{ErrorCode, SharedRefusal};
use nessa_protocol::product::generated::{
    product_method, AgentsFollowParams, ArtifactFollowParams, ConversationFollowListParams,
    ConversationFollowViewParams, EmptyResult, FollowErrorCode, FollowsStopParams,
    GrantsFollowParams, IssueFollowParams, FOLLOW_ASK_AGAIN_MS, MAX_CONNECTION_FOLLOWS,
    MAX_CONNECTION_FOLLOW_READS,
};
use nessa_protocol::protocol::{OutgoingMessage, RequestFrame};
use nessa_timer::clock;
use serde::de::DeserializeOwned;
use std::{sync::Arc, time::Duration};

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
    deliveries: Arc<SubscriptionDeliveries>,
    focus: Option<WindowFocus>,
}

impl ConnectionFollows {
    pub fn new(
        name: Arc<GatewayName>,
        deliveries: Arc<SubscriptionDeliveries>,
        focus: Option<WindowFocus>,
    ) -> Self {
        Self {
            follows: Follows::new(SocketWriter::new(deliveries.clone()), name, LIMITS),
            deliveries,
            focus,
        }
    }

    pub fn method(method: &str) -> bool {
        matches!(
            method,
            product_method::AGENTS_FOLLOW
                | product_method::ARTIFACT_FOLLOW
                | product_method::CONVERSATION_FOLLOW_LIST
                | product_method::CONVERSATION_FOLLOW_VIEW
                | product_method::GRANTS_FOLLOW
                | product_method::ISSUE_FOLLOW
                | product_method::FOLLOWS_STOP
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
        self.deliveries
            .answer(answer, clock::now() + WRITE_TIMEOUT, None);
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
        if frame.method == product_method::FOLLOWS_STOP {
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
        if frame.method == product_method::ARTIFACT_FOLLOW {
            none_is_null(frame, &["conversationId"])?;
            let follow: ArtifactFollowParams = params(frame)?;
            let artifact =
                artifact(&follow.artifact_id).map_err(|_| SharedRefusal::InvalidRequest.code())?;
            let also = match follow.conversation_id {
                Some(_) => Also::Nothing,
                None => Also::OwnSession,
            };
            let source = OneArtifact::new(state, artifact, follow.conversation_id);
            let access = access(product_method::ARTIFACT_FOLLOW, also);
            return self.open(follow.follow_id, None, source, access);
        }
        if frame.method == product_method::CONVERSATION_FOLLOW_LIST {
            none_is_null(frame, &["after", "archived"])?;
            let follow: ConversationFollowListParams = params(frame)?;
            let archived = follow.archived.unwrap_or(false);
            let source = ConversationList::new(state, &follow.follow_id, archived);
            let access = access(product_method::CONVERSATION_FOLLOW_LIST, Also::Nothing);
            return self.open(follow.follow_id, follow.after, source, access);
        }
        if frame.method == product_method::CONVERSATION_FOLLOW_VIEW {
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
        if frame.method == product_method::GRANTS_FOLLOW {
            none_is_null(frame, &["after"])?;
            let follow: GrantsFollowParams = params(frame)?;
            let access = access(product_method::GRANTS_FOLLOW, Also::Nothing);
            return self.open(follow.follow_id, follow.after, Grants::new(state), access);
        }
        if frame.method == product_method::ISSUE_FOLLOW {
            none_is_null(frame, &["projectId", "owner", "after", "closedSince"])?;
            let follow: IssueFollowParams = params(frame)?;
            let source = Issues::new(state, session, &follow)
                .ok_or_else(|| SharedRefusal::InvalidRequest.code())?;
            let access = access(
                product_method::ISSUE_FOLLOW,
                Also::Board(Box::new(source.board())),
            );
            return self.open(follow.follow_id, follow.after, source, access);
        }
        let follow: AgentsFollowParams = params(frame)?;
        let access = access(product_method::AGENTS_FOLLOW, Also::Nothing);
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
