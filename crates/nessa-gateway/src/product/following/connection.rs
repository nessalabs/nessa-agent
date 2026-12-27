use super::{
    access::{Also, AreaFollowAccess, MeteredFollowSource, SessionAccess},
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
use nessa_gateway_frame::{none_is_null, ConnectionId, FollowAsk};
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

    pub fn handles(openers: &nessa_gateway_frame::FollowOpeners, method: &str) -> bool {
        Self::method(method) || openers.answers(method)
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
            let source = MeteredFollowSource {
                state: state.clone(),
                source: ready.source,
            };
            return self.open(ready.follow_id, ready.after, source, access);
        }
        let access = |method, also| SessionAccess {
            state: state.clone(),
            asker: asker.clone(),
            method,
            also,
        };
        if frame.method == nessa_contract_work::methods::names::ARTIFACTS_FOLLOW {
            none_is_null(&frame.params, &["sessionId"])?;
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
            none_is_null(&frame.params, &["after", "archived"])?;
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
            none_is_null(&frame.params, &["after", "from", "kinds"])?;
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
            none_is_null(&frame.params, &["after"])?;
            let follow: GrantsFollowParams = params(frame)?;
            let access = access(
                nessa_contract_people::methods::names::GRANTS_FOLLOW,
                Also::Nothing,
            );
            return self.open(follow.follow_id, follow.after, Grants::new(state), access);
        }
        if frame.method == nessa_contract_work::methods::names::ISSUES_FOLLOW {
            none_is_null(&frame.params, &["projectId", "owner", "after", "closedSince"])?;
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
            none_is_null(&frame.params, &["after", "prefix"])?;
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
        if frame.method == nessa_contract_machines::methods::names::AGENTS_FOLLOW {
            let follow: AgentsFollowParams = params(frame)?;
            let access = access(
                nessa_contract_machines::methods::names::AGENTS_FOLLOW,
                Also::Nothing,
            );
            return self.open(follow.follow_id, None, Agents::new(state), access);
        }
        Err(SharedRefusal::NotSupported.code())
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::product::state::ProductDependencies;
    use async_trait::async_trait;
    use nessa_auth::application::dto::CredentialTransitionDto;
    use nessa_auth::application::origin::CredentialOrigin;
    use nessa_auth::application::pairing::{OwnerPhonePurpose, OwnerPhonePurposeSource};
    use nessa_auth::application::ports::{
        AccessError, AccessReader, AccessSnapshot, Clock, CredentialEvidence, CredentialVerifier,
        PersonStanding, PortFuture, VerifiedCredential,
    };
    use nessa_auth::application::session::{AuthenticateSession, AuthenticatedSession};
    use nessa_auth::domain::{
        Action, AudienceId, Credential, CredentialId, Grant, Initiator, IssuanceCause, Membership,
        MembershipId, MembershipRole, MembershipStatus, OrganizationId, PrincipalId, PrincipalKind,
        Resource, ResourceId,
    };
    use nessa_auth_adapters::cedar::CedarPolicyEvaluator;
    use nessa_gateway_follows::{NotRead, Place, Read, Row, Then, Woken};
    use nessa_gateway_frame::follows::Admitted;
    use nessa_gateway_frame::{
        ConnectionIds, FollowCheck, FollowOpeners, OpensFollows, ReadyFollow,
    };
    use serde::Serialize;
    use serde_json::{json, Value};
    use std::collections::HashMap;
    use std::sync::{Arc, Mutex};
    use tokio::sync::Notify;

    struct FixedClock;

    impl Clock for FixedClock {
        fn unix_milliseconds(&self) -> u64 {
            150_000
        }
    }

    struct IdVerifier;

    impl CredentialVerifier for IdVerifier {
        fn verify<'a>(
            &'a self,
            evidence: &'a CredentialEvidence,
            _audience: &'a AudienceId,
        ) -> PortFuture<'a, VerifiedCredential> {
            let id = std::str::from_utf8(evidence.expose_bytes())
                .map_err(|_| AccessError::InvalidCredential)
                .and_then(|text| {
                    CredentialId::new(text).map_err(|_| AccessError::InvalidCredential)
                });
            Box::pin(async move {
                Ok(VerifiedCredential {
                    credential_id: id?,
                    expires_at: Some(500),
                })
            })
        }
    }

    struct NoopPhonePurpose;

    impl OwnerPhonePurposeSource for NoopPhonePurpose {
        fn owner_phone_purpose<'a>(
            &'a self,
            _session: &'a AuthenticatedSession,
            _clock: &'a dyn Clock,
        ) -> PortFuture<'a, Option<OwnerPhonePurpose>> {
            Box::pin(async { Ok(None) })
        }
    }

    type PermitWatch = Arc<Mutex<Option<(Arc<Semaphore>, usize)>>>;

    struct RecordingAccess {
        snapshots: HashMap<String, AccessSnapshot>,
        events: Arc<Mutex<Vec<&'static str>>>,
        permits: PermitWatch,
    }

    impl AccessReader for RecordingAccess {
        fn read<'a>(&'a self, credential: &'a CredentialId) -> PortFuture<'a, AccessSnapshot> {
            if let Some((semaphore, total)) = self.permits.lock().unwrap().as_ref() {
                assert_eq!(semaphore.available_permits(), total - 1);
                self.events.lock().unwrap().push("admit");
            }
            let entry = self
                .snapshots
                .get(credential.as_str())
                .cloned()
                .ok_or(AccessError::InvalidCredential);
            Box::pin(async move { entry })
        }
    }

    fn snapshot_for(credential_id: &str, grants: &[&str]) -> AccessSnapshot {
        let org = OrganizationId::new("org-1").unwrap();
        let principal = PrincipalId::new("owner-1").unwrap();
        let membership_id = MembershipId::new("member-1").unwrap();
        let cred_id = CredentialId::new(credential_id).unwrap();
        let audience = AudienceId::new("gateway-1").unwrap();
        let resource = Resource::new(org.clone(), ResourceId::new("gateway-1").unwrap());
        let grant_list = grants
            .iter()
            .map(|action| Grant::new(Action::new(*action).unwrap(), resource.clone()))
            .collect();
        let credential = Credential::new(
            cred_id,
            principal.clone(),
            org.clone(),
            audience,
            100,
            500,
            grant_list,
        )
        .unwrap();
        let issued = credential
            .issued(IssuanceCause::Bootstrap, Initiator::LocalOperator)
            .unwrap();
        let origin = CredentialOrigin::restore(
            CredentialTransitionDto::record(&issued, 1, 1, None),
            &credential,
        )
        .unwrap();
        let membership = Membership::new(
            membership_id,
            principal,
            org,
            MembershipRole::Admin,
            MembershipStatus::Active,
        );
        AccessSnapshot {
            revocation: None,
            credential,
            membership,
            principal_kind: PrincipalKind::Human,
            standing: PersonStanding::Active,
            view_revision: None,
            revision: 1,
            origin,
        }
    }

    async fn authenticate(credential_id: &str, snapshot: AccessSnapshot) -> AuthenticatedSession {
        let policy = CedarPolicyEvaluator::new().unwrap();
        let verifier = IdVerifier;
        let clock = FixedClock;
        let mut snapshots = HashMap::new();
        snapshots.insert(credential_id.to_owned(), snapshot);
        let access = RecordingAccess {
            snapshots,
            events: Arc::new(Mutex::new(Vec::new())),
            permits: Arc::new(Mutex::new(None)),
        };
        AuthenticateSession {
            policy: &policy,
            verifier: &verifier,
            access: &access,
            clock: &clock,
        }
        .execute(
            &CredentialEvidence::new(credential_id.as_bytes().to_vec()).unwrap(),
            &AudienceId::new("gateway-1").unwrap(),
        )
        .await
        .unwrap()
    }

    fn route_state(
        credential_id: &str,
        snapshot: AccessSnapshot,
        events: Arc<Mutex<Vec<&'static str>>>,
    ) -> ProductRouteState {
        let mut snapshots = HashMap::new();
        snapshots.insert(credential_id.to_owned(), snapshot);
        let permits = Arc::new(Mutex::new(None));
        let access = Arc::new(RecordingAccess {
            snapshots,
            events,
            permits: permits.clone(),
        });
        let state = ProductRouteState::new(
            ResourceId::new("gateway-1").unwrap(),
            OrganizationId::new("org-1").unwrap(),
            AudienceId::new("gateway-1").unwrap(),
            ProductDependencies {
                verifier: Arc::new(IdVerifier),
                access,
                clock: Arc::new(FixedClock),
                policy: Arc::new(CedarPolicyEvaluator::new().unwrap()),
                owner_phone_purpose: Arc::new(NoopPhonePurpose),
                owner_phone_policy: Arc::new(
                    nessa_conversation_stores::infrastructure::CedarOwnerPhonePolicyEvaluator::new(
                    )
                    .unwrap(),
                ),
                owner_phone_receivers: None,
                uptime_clock: crate::app::dependencies::RuntimeDependencies::default().clock,
                agents: Arc::new(crate::product::shown_agents::stand_in::ListedAgents::default()),
            },
        );
        let semaphore = state.admission.requests().clone();
        let total = semaphore.available_permits();
        *permits.lock().unwrap() = Some((semaphore, total));
        state
    }

    fn connection_follows() -> ConnectionFollows {
        ConnectionFollows::new(
            ConnectionIds::default().next(),
            Arc::new(GatewayName::new("gateway1").unwrap()),
            Arc::new(EventSequence::default()),
            None,
        )
    }

    #[tokio::test]
    async fn unknown_method_returns_not_supported_instead_of_agents() {
        let snapshot = snapshot_for("cred-1", &["agents.read"]);
        let session = authenticate("cred-1", snapshot.clone()).await;
        let state = route_state("cred-1", snapshot, Arc::new(Mutex::new(Vec::new())));
        let asker = Asker::Person(session);
        let mut follows = connection_follows();
        let frame = RequestFrame {
            kind: "req".to_owned(),
            id: "req-1".to_owned(),
            method: "unknown.follow".to_owned(),
            params: json!({ "followId": "f1" }),
        };
        assert_eq!(
            follows.handle(&state, &asker, &frame),
            Err(SharedRefusal::NotSupported.code())
        );
    }

    struct Proof {
        tag: &'static str,
    }

    #[derive(Serialize)]
    struct TestChange {
        tag: &'static str,
    }

    struct PermitCheck {
        events: Arc<Mutex<Vec<&'static str>>>,
        semaphore: Arc<Semaphore>,
        total: usize,
    }

    #[async_trait]
    impl FollowCheck for PermitCheck {
        type Proof = Proof;

        async fn check(&self, _session: &AuthenticatedSession) -> Result<Proof, NotRead> {
            assert_eq!(self.semaphore.available_permits(), self.total - 1);
            self.events.lock().unwrap().push("check");
            Ok(Proof { tag: "checked" })
        }
    }

    struct PermitSource {
        events: Arc<Mutex<Vec<&'static str>>>,
        semaphore: Arc<Semaphore>,
        total: usize,
        read_done: Arc<Notify>,
        fail_later_once: bool,
    }

    #[async_trait]
    impl Followed for PermitSource {
        type Caller = Admitted<Proof>;
        type Change = TestChange;

        async fn changed(&mut self) -> Woken {
            std::future::pending().await
        }

        async fn read(
            &mut self,
            caller: &Admitted<Proof>,
            _after: Option<&Place>,
        ) -> Result<Read<TestChange>, NotRead> {
            assert_eq!(self.semaphore.available_permits(), self.total - 1);
            assert_eq!(caller.proof.tag, "checked");
            self.events.lock().unwrap().push("read");
            if self.fail_later_once {
                self.fail_later_once = false;
                return Err(NotRead::Later(Duration::from_millis(10)));
            }
            self.read_done.notify_one();
            Ok(Read {
                start: true,
                changes: vec![Row {
                    change: TestChange {
                        tag: caller.proof.tag,
                    },
                    place: Some(Place::new("p1")),
                }],
                then: Then::Rest {
                    place: Some(Place::new("p1")),
                    facts: Vec::new(),
                    look_again: None,
                },
            })
        }
    }

    struct TestOpener {
        events: Arc<Mutex<Vec<&'static str>>>,
        semaphore: Arc<Semaphore>,
        total: usize,
        read_done: Arc<Notify>,
    }

    impl OpensFollows for TestOpener {
        fn methods(&self) -> &'static [&'static str] {
            &[nessa_contract_machines::methods::names::AGENTS_FOLLOW]
        }

        fn open(&self, ask: FollowAsk) -> Result<ReadyFollow, &'static str> {
            let follow_id = ask
                .params
                .get("followId")
                .and_then(Value::as_str)
                .ok_or(SharedRefusal::InvalidRequest.code())?
                .to_owned();
            Ok(ReadyFollow::guarded(
                follow_id,
                None,
                PermitSource {
                    events: self.events.clone(),
                    semaphore: self.semaphore.clone(),
                    total: self.total,
                    read_done: self.read_done.clone(),
                    fail_later_once: false,
                },
                PermitCheck {
                    events: self.events.clone(),
                    semaphore: self.semaphore.clone(),
                    total: self.total,
                },
            ))
        }
    }

    #[tokio::test]
    async fn area_follow_acquires_request_turn_for_admit_check_and_read() {
        let events = Arc::new(Mutex::new(Vec::new()));
        let snapshot = snapshot_for("cred-1", &["agents.read"]);
        let session = authenticate("cred-1", snapshot.clone()).await;
        let state = route_state("cred-1", snapshot, events.clone());
        let semaphore = state.admission.requests().clone();
        let total = semaphore.available_permits();
        let read_done = Arc::new(Notify::new());
        let state = state.with_follow_openers(FollowOpeners::new().and(Arc::new(TestOpener {
            events: events.clone(),
            semaphore: semaphore.clone(),
            total,
            read_done: read_done.clone(),
        })));
        let asker = Asker::Person(session);
        let mut follows = connection_follows();
        let frame = RequestFrame {
            kind: "req".to_owned(),
            id: "req-2".to_owned(),
            method: nessa_contract_machines::methods::names::AGENTS_FOLLOW.to_owned(),
            params: json!({ "followId": "f1" }),
        };
        assert_eq!(follows.handle(&state, &asker, &frame), Ok(()));
        read_done.notified().await;
        tokio::task::yield_now().await;
        let recorded = events.lock().unwrap().clone();
        assert!(recorded.len() >= 4);
        assert_eq!(&recorded[..4], &["admit", "admit", "check", "read"]);
        drop(follows);
        tokio::task::yield_now().await;
        assert_eq!(semaphore.available_permits(), total);
    }

    #[tokio::test]
    async fn metered_follow_source_drops_request_turn_on_later() {
        let events = Arc::new(Mutex::new(Vec::new()));
        let snapshot = snapshot_for("cred-1", &["agents.read"]);
        let session = authenticate("cred-1", snapshot.clone()).await;
        let state = route_state("cred-1", snapshot, events.clone());
        let semaphore = state.admission.requests().clone();
        let total = semaphore.available_permits();
        let ready = ReadyFollow::guarded(
            "f-later".to_owned(),
            None,
            PermitSource {
                events: events.clone(),
                semaphore: semaphore.clone(),
                total,
                read_done: Arc::new(Notify::new()),
                fail_later_once: true,
            },
            PermitCheck {
                events: events.clone(),
                semaphore: semaphore.clone(),
                total,
            },
        );
        let access = AreaFollowAccess {
            state: state.clone(),
            asker: Asker::Person(session),
            method: nessa_contract_machines::methods::names::AGENTS_FOLLOW,
            check: ready.check,
        };
        let caller = access.admit().await.unwrap();
        assert_eq!(semaphore.available_permits(), total);
        let mut metered = MeteredFollowSource {
            state,
            source: ready.source,
        };
        assert_eq!(
            metered.read(&caller, None).await,
            Err(NotRead::Later(Duration::from_millis(10)))
        );
        assert_eq!(semaphore.available_permits(), total);
        let read = metered.read(&caller, None).await.unwrap();
        assert_eq!(read.changes[0].change, json!({ "tag": "checked" }));
        assert_eq!(semaphore.available_permits(), total);
        assert_eq!(
            events.lock().unwrap().as_slice(),
            &["admit", "admit", "check", "read", "read"]
        );
    }

    struct CustomMethodOpener {
        opened: Arc<Notify>,
    }

    impl OpensFollows for CustomMethodOpener {
        fn methods(&self) -> &'static [&'static str] {
            &["custom.follow"]
        }

        fn open(&self, ask: FollowAsk) -> Result<ReadyFollow, &'static str> {
            let follow_id = ask
                .params
                .get("followId")
                .and_then(Value::as_str)
                .ok_or(SharedRefusal::InvalidRequest.code())?
                .to_owned();
            self.opened.notify_one();
            struct IdleSource;
            #[async_trait]
            impl Followed for IdleSource {
                type Caller = AuthenticatedSession;
                type Change = TestChange;

                async fn changed(&mut self) -> Woken {
                    std::future::pending().await
                }

                async fn read(
                    &mut self,
                    _caller: &AuthenticatedSession,
                    _after: Option<&Place>,
                ) -> Result<Read<TestChange>, NotRead> {
                    Err(NotRead::Later(Duration::from_secs(60)))
                }
            }
            Ok(ReadyFollow::new(follow_id, None, IdleSource))
        }
    }

    #[tokio::test]
    async fn registered_follow_opener_method_is_classified_and_routed_through_answer() {
        let events = Arc::new(Mutex::new(Vec::new()));
        let snapshot = snapshot_for("cred-1", &["agents.read"]);
        let session = authenticate("cred-1", snapshot.clone()).await;
        let state = route_state("cred-1", snapshot, events);
        let opened = Arc::new(Notify::new());
        assert!(!ConnectionFollows::method("custom.follow"));
        assert!(!ConnectionFollows::handles(
            &state.follow_openers,
            "custom.follow"
        ));
        let state = state.with_follow_openers(FollowOpeners::new().and(Arc::new(
            CustomMethodOpener {
                opened: opened.clone(),
            },
        )));
        assert!(ConnectionFollows::handles(
            &state.follow_openers,
            "custom.follow"
        ));
        let asker = Asker::Person(session);
        let mut follows = connection_follows();
        let frame = RequestFrame {
            kind: "req".to_owned(),
            id: "req-custom".to_owned(),
            method: "custom.follow".to_owned(),
            params: json!({ "followId": "f-custom" }),
        };
        assert!(follows.answer(&state, &asker, &frame).is_ok());
        opened.notified().await;
        assert_eq!(follows.deliveries().answers_waiting(), 1);
    }
}
