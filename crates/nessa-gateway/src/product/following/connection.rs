use super::{
    access::{Also, AreaFollowAccess, SessionAccess},
    agents::Agents,
    artifact::OneArtifact,
    asker::Asker,
    delivery::Deliveries,
    events::{ChatEvents, EventsAccess, MOST_EVENT_READERS},
    grants::Grants,
    issues::Issues,
    list::ConversationList,
    outlet::{SocketWriter, WRITE_TIMEOUT},
    records::Records,
    turn::OneTurn,
    view::{ChatView, ViewAccess},
    workflows::Workflows,
};
use crate::conversation::application::WindowFocus;
use crate::product::{
    conversation::conversation_id,
    event_sequence::EventSequence,
    passive_read::deadlines::PASSIVE_READ_TIMEOUT,
    refusals::nothing_done,
    shown_workflows::WorkflowsPicture,
    socket::{success, valid_product_request},
    state::{note_limit, ProductRouteState},
};
use nessa_agent_ports::agent_execution::sessions::ArtifactId;
use nessa_app_package::RecordPrefix;
use nessa_contract_desk::shapes::FollowsStopParams;
use nessa_contract_machines::shapes::AgentsFollowParams;
use nessa_contract_people::shapes::GrantsFollowParams;
use nessa_contract_sessions::shapes::SessionsFollowListParams;
use nessa_contract_sessions::shapes::SessionsFollowParams;
use nessa_contract_sessions::shapes::SessionsFollowViewParams;
use nessa_contract_sessions::shapes::TurnsFollowViewParams;
use nessa_contract_work::shapes::{
    ArtifactsFollowParams, IssuesFollowParams, RecordsFollowParams, WorkflowRunsFollowListParams,
    WorkflowRunsFollowViewParams, WorkflowsFollowListParams,
};
use nessa_gateway_follows::{Access, Followed, Follows, GatewayName, Limits, NotOpened, Opening};
use nessa_gateway_frame::{ConnectionId, FollowAsk};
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
    connection: ConnectionId,
    follows: Follows<SocketWriter>,
    deliveries: Arc<Deliveries>,
    focus: Option<WindowFocus>,
    event_readers: Arc<Semaphore>,
}

impl ConnectionFollows {
    pub fn new(
        connection: ConnectionId,
        name: Arc<GatewayName>,
        sequence: Arc<EventSequence>,
        focus: Option<WindowFocus>,
    ) -> Self {
        let deliveries = Arc::new(Deliveries::new(sequence));
        Self {
            connection,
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
                | nessa_contract_work::methods::names::ARTIFACTS_FOLLOW
                | nessa_contract_sessions::methods::names::SESSIONS_FOLLOW
                | nessa_contract_sessions::methods::names::SESSIONS_FOLLOW_LIST
                | nessa_contract_sessions::methods::names::SESSIONS_FOLLOW_VIEW
                | nessa_contract_sessions::methods::names::TURNS_FOLLOW_VIEW
                | nessa_contract_people::methods::names::GRANTS_FOLLOW
                | nessa_contract_work::methods::names::ISSUES_FOLLOW
                | nessa_contract_work::methods::names::RECORDS_FOLLOW
                | nessa_contract_work::methods::names::WORKFLOWS_FOLLOW_LIST
                | nessa_contract_work::methods::names::WORKFLOW_RUNS_FOLLOW_LIST
                | nessa_contract_work::methods::names::WORKFLOW_RUNS_FOLLOW_VIEW
                | nessa_contract_desk::methods::names::FOLLOWS_STOP
        )
    }

    pub fn answer(
        &mut self,
        state: &ProductRouteState,
        asker: &Asker,
        frame: &RequestFrame,
    ) -> Result<(), NoRoom> {
        self.has_room()?;
        let answer = match self.handle(state, asker, frame) {
            Ok(()) => success(&frame.id, &EmptyResult {}),
            Err(code) => nothing_done(&frame.id, code),
        };
        self.say(answer);
        Ok(())
    }

    pub fn stop(&mut self, frame: &RequestFrame) -> Result<(), NoRoom> {
        self.has_room()?;
        let answer = match self.stopped(frame) {
            Ok(()) => success(&frame.id, &EmptyResult {}),
            Err(code) => nothing_done(&frame.id, code),
        };
        self.say(answer);
        Ok(())
    }

    fn stopped(&mut self, frame: &RequestFrame) -> Result<(), &'static str> {
        let stop: FollowsStopParams = params(frame)?;
        self.follows.stop(&stop.follow_id);
        Ok(())
    }

    pub fn refuse(&self, request: &str, code: &'static str) -> Result<(), NoRoom> {
        self.reply(nothing_done(request, code))
    }

    pub fn reply(&self, answer: OutgoingMessage) -> Result<(), NoRoom> {
        self.has_room()?;
        self.say(answer);
        Ok(())
    }

    fn has_room(&self) -> Result<(), NoRoom> {
        if self.deliveries.answers_waiting() >= MOST_ANSWERS_WAITING {
            note_limit("socket.follow_answers");
            return Err(NoRoom);
        }
        Ok(())
    }

    fn say(&self, answer: OutgoingMessage) {
        self.deliveries.answer(answer, clock::now() + WRITE_TIMEOUT);
    }

    fn handle(
        &mut self,
        state: &ProductRouteState,
        asker: &Asker,
        frame: &RequestFrame,
    ) -> Result<(), &'static str> {
        if !valid_product_request(frame) {
            return Err(SharedRefusal::InvalidRequest.code());
        }
        if frame.method == nessa_contract_desk::methods::names::FOLLOWS_STOP {
            return self.stopped(frame);
        }
        if let Some(method) = state.follow_openers.method(&frame.method) {
            let ask = FollowAsk {
                connection: self.connection,
                session: asker.session().clone(),
                person: asker.person().clone(),
                app: match asker {
                    Asker::Person(_) => None,
                    Asker::App(app) => Some(app.app().clone()),
                },
                method,
                params: frame.params.clone(),
            };
            let ready = state
                .follow_openers
                .open(ask)
                .expect("method found in follow_openers")?;
            let access = AreaFollowAccess {
                state: state.clone(),
                asker: asker.clone(),
                method,
                check: ready.check,
            };
            return self.open(ready.follow_id, ready.after, ready.source, access);
        }
        let access = |method, also| SessionAccess {
            state: state.clone(),
            asker: asker.clone(),
            method,
            also,
        };
        if frame.method == nessa_contract_work::methods::names::ARTIFACTS_FOLLOW {
            none_is_null(frame, &["sessionId"])?;
            let follow: ArtifactsFollowParams = params(frame)?;
            let artifact = ArtifactId::parse(&follow.artifact_id)
                .map_err(|_| SharedRefusal::InvalidRequest.code())?;
            let chat = follow.session_id.as_deref().map(conversation_id);
            let chat = chat
                .transpose()
                .map_err(|_| SharedRefusal::InvalidRequest.code())?;
            if chat.is_none() && matches!(asker, Asker::App(_)) {
                return Err(SharedRefusal::InvalidRequest.code());
            }
            let also = chat.clone().map_or(Also::OwnSession, Also::Chat);
            let source = OneArtifact::new(state, artifact, chat);
            let access = access(nessa_contract_work::methods::names::ARTIFACTS_FOLLOW, also);
            return self.open(follow.follow_id, None, source, access);
        }
        if frame.method == nessa_contract_sessions::methods::names::SESSIONS_FOLLOW_LIST {
            none_is_null(frame, &["after", "archived"])?;
            let follow: SessionsFollowListParams = params(frame)?;
            let archived = follow.archived.unwrap_or(false);
            let source = ConversationList::new(state, &follow.follow_id, archived);
            let access = access(
                nessa_contract_sessions::methods::names::SESSIONS_FOLLOW_LIST,
                Also::Nothing,
            );
            return self.open(follow.follow_id, follow.after, source, access);
        }
        if frame.method == nessa_contract_sessions::methods::names::SESSIONS_FOLLOW_VIEW {
            let follow: SessionsFollowViewParams = params(frame)?;
            let conversation = conversation_id(&follow.session_id)
                .map_err(|_| SharedRefusal::InvalidRequest.code())?;
            let source = ChatView::new(state, conversation.clone(), self.focus.as_ref());
            let access = ViewAccess {
                state: state.clone(),
                asker: asker.clone(),
                conversation,
            };
            return self.open(follow.follow_id, None, source, access);
        }
        if frame.method == nessa_contract_sessions::methods::names::SESSIONS_FOLLOW {
            none_is_null(frame, &["after", "from", "kinds"])?;
            let follow: SessionsFollowParams = params(frame)?;
            let conversation = conversation_id(&follow.session_id)
                .map_err(|_| SharedRefusal::InvalidRequest.code())?;
            let source = ChatEvents::new(state, conversation.clone(), &follow, &self.event_readers)
                .ok_or_else(|| SharedRefusal::InvalidRequest.code())?;
            let access = EventsAccess {
                state: state.clone(),
                asker: asker.clone(),
                conversation,
                follow_id: follow.follow_id.clone(),
                method: nessa_contract_sessions::methods::names::SESSIONS_FOLLOW,
            };
            return self.open(follow.follow_id, follow.after, source, access);
        }
        if frame.method == nessa_contract_sessions::methods::names::TURNS_FOLLOW_VIEW {
            let follow: TurnsFollowViewParams = params(frame)?;
            let conversation = conversation_id(&follow.session_id)
                .map_err(|_| SharedRefusal::InvalidRequest.code())?;
            let source = OneTurn::new(state, conversation.clone(), follow.turn_id);
            let access = EventsAccess {
                state: state.clone(),
                asker: asker.clone(),
                conversation,
                follow_id: follow.follow_id.clone(),
                method: nessa_contract_sessions::methods::names::TURNS_FOLLOW_VIEW,
            };
            return self.open(follow.follow_id, None, source, access);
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
        if frame.method == nessa_contract_work::methods::names::ISSUES_FOLLOW {
            none_is_null(frame, &["projectId", "owner", "after", "closedSince"])?;
            let follow: IssuesFollowParams = params(frame)?;
            let source = Issues::new(state, asker, &follow)
                .ok_or_else(|| SharedRefusal::InvalidRequest.code())?;
            let access = access(
                nessa_contract_work::methods::names::ISSUES_FOLLOW,
                Also::Board(Box::new(source.board())),
            );
            return self.open(follow.follow_id, follow.after, source, access);
        }
        if frame.method == nessa_contract_work::methods::names::RECORDS_FOLLOW {
            none_is_null(frame, &["after", "prefix"])?;
            let follow: RecordsFollowParams = params(frame)?;
            let Asker::App(app) = asker else {
                return Err(SharedRefusal::NotAllowed.code());
            };
            let prefix = RecordPrefix::new(follow.prefix.unwrap_or_default())
                .map_err(|_| SharedRefusal::InvalidRequest.code())?;
            let source = Records::new(state, app.app().clone(), prefix);
            let access = access(
                nessa_contract_work::methods::names::RECORDS_FOLLOW,
                Also::Nothing,
            );
            return self.open(follow.follow_id, follow.after, source, access);
        }
        if let Some((method, follow_id, what)) = of_workflows(frame)? {
            let source = Workflows::new(state, asker, what);
            return self.open(follow_id, None, source, access(method, Also::Nothing));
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

type OfWorkflows = (&'static str, String, WorkflowsPicture);

fn of_workflows(frame: &RequestFrame) -> Result<Option<OfWorkflows>, &'static str> {
    use nessa_contract_work::methods::names::{
        WORKFLOWS_FOLLOW_LIST, WORKFLOW_RUNS_FOLLOW_LIST, WORKFLOW_RUNS_FOLLOW_VIEW,
    };
    Ok(match frame.method.as_str() {
        WORKFLOWS_FOLLOW_LIST => {
            let follow: WorkflowsFollowListParams = params(frame)?;
            let what = WorkflowsPicture::List;
            Some((WORKFLOWS_FOLLOW_LIST, follow.follow_id, what))
        }
        WORKFLOW_RUNS_FOLLOW_LIST => {
            let follow: WorkflowRunsFollowListParams = params(frame)?;
            let what = WorkflowsPicture::RunsOf(follow.workflow_id);
            Some((WORKFLOW_RUNS_FOLLOW_LIST, follow.follow_id, what))
        }
        WORKFLOW_RUNS_FOLLOW_VIEW => {
            let follow: WorkflowRunsFollowViewParams = params(frame)?;
            let what = WorkflowsPicture::Run(follow.run_id);
            Some((WORKFLOW_RUNS_FOLLOW_VIEW, follow.follow_id, what))
        }
        _ => None,
    })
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
