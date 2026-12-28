use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use async_trait::async_trait;
use futures_util::FutureExt;
use nessa_auth_adapters::cedar::CedarPolicyEvaluator;
use nessa_auth_ports::application::dto::CredentialTransitionDto;
use nessa_auth_ports::application::origin::CredentialOrigin;
use nessa_auth_ports::application::ports::{
    AccessError, AccessReader, AccessSnapshot, Clock, CredentialEvidence, CredentialVerifier,
    PersonStanding, PortFuture, VerifiedCredential,
};
use nessa_auth_ports::application::session::{AuthenticateSession, AuthenticatedSession};
use nessa_auth_ports::domain::{
    Action, AudienceId, Credential, CredentialId, Grant, Initiator, IssuanceCause, Membership,
    MembershipId, MembershipRole, MembershipStatus, OrganizationId, PrincipalId, PrincipalKind,
    Resource,
};
use nessa_product_values::{ErrorCode, Method};
use serde_json::Value;
use tokio::sync::Semaphore;

use crate::caller::{AdmittedAs, Caller, Connected};
use crate::connection::{ConnectionGone, ConnectionId, ConnectionIds, Event, Opened, Tell};
use crate::end::End;
use crate::handle::{Handle, Refused};
use crate::ports::{Allowed, Ends, Gate, NotAdmitted, Refusal, Wire};
use crate::standing::AskAgain;

const NOW: u64 = 100;
const GATEWAY: &str = "gateway";

pub fn person(principal: &str, organization: &str) -> AuthenticatedSession {
    let standing = SignedIn::now(principal, organization, MembershipRole::Admin);
    AuthenticateSession {
        policy: &CedarPolicyEvaluator::new().expect("the shipped policies load"),
        verifier: &standing,
        access: &standing,
        clock: &standing,
    }
    .execute(
        &CredentialEvidence::new(b"secret".to_vec()).expect("the evidence is well formed"),
        &AudienceId::new(GATEWAY).expect("the audience is well formed"),
    )
    .now_or_never()
    .expect("the stand-ins answer at once")
    .expect("the person may sign in")
}

pub fn admitted(session: AuthenticatedSession, admitted_as: AdmittedAs) -> Caller {
    Caller::new(connected(session), admitted_as, "frame".to_owned())
}

pub fn owner(session: AuthenticatedSession) -> Caller {
    admitted(session, AdmittedAs::Owner)
}

pub fn owner_using(client: Option<&str>, session: AuthenticatedSession) -> Caller {
    let connected = Connected {
        client: client.map(Into::into),
        ..connected(session)
    };
    Caller::new(connected, AdmittedAs::Owner, "frame".to_owned())
}

pub fn owner_on(connection: &StandInConnection, session: AuthenticatedSession) -> Caller {
    admitted_on(connection, session, AdmittedAs::Owner)
}

pub fn admitted_on(
    connection: &StandInConnection,
    session: AuthenticatedSession,
    admitted_as: AdmittedAs,
) -> Caller {
    let connected = Connected {
        connection: connection.id,
        ..connected(session)
    };
    Caller::new(connected, admitted_as, "frame".to_owned())
}

pub fn connected(session: AuthenticatedSession) -> Connected {
    Connected {
        session,
        connection: ConnectionIds::default().next(),
        client: Some("stand-in".into()),
        asks: Arc::new(StandInStanding::default()),
    }
}

#[derive(Default)]
pub struct StandInStanding {
    asked: Mutex<Vec<&'static str>>,
    lost: AtomicBool,
}

impl StandInStanding {
    pub fn is_lost(&self) {
        self.lost.store(true, Ordering::SeqCst);
    }

    pub fn asked(&self) -> Vec<&'static str> {
        read(&self.asked)
    }
}

#[async_trait]
impl AskAgain for StandInStanding {
    async fn may_call(
        &self,
        _: &AuthenticatedSession,
        method: &'static str,
    ) -> Result<bool, AccessError> {
        keep(&self.asked, &method);
        Ok(!self.lost.load(Ordering::SeqCst))
    }

    async fn may_reach(&self, method: &'static str, _: &str) -> Result<bool, AccessError> {
        keep(&self.asked, &method);
        Ok(!self.lost.load(Ordering::SeqCst))
    }
}

#[derive(Debug, PartialEq)]
pub enum Happened {
    Nothing,
    Unknown,
}

pub type Said = (Happened, &'static str, Option<Value>);

pub async fn ask<M: Method>(
    area: &impl Handle<M>,
    caller: &Caller,
    params: Value,
) -> Result<Value, Said> {
    let params = serde_json::from_value::<M::Params>(params).expect("the params are the method's");
    let answer = area.handle(caller, params).await;
    answer
        .map(|answer| serde_json::to_value(answer).unwrap())
        .map_err(|refused| match refused {
            Refused::Because(code) => (Happened::Nothing, code.code(), code.details()),
            Refused::Unknown(code) => (Happened::Unknown, code.code(), code.details()),
            Refused::Shared(code) => (Happened::Nothing, code.code(), code.details()),
            Refused::UnknownShared(code) => (Happened::Unknown, code.code(), code.details()),
        })
}

fn snapshot(
    principal: &str,
    organization: &str,
    role: MembershipRole,
    grants: Vec<Grant>,
) -> AccessSnapshot {
    let principal = PrincipalId::new(principal).expect("a principal id");
    let organization = OrganizationId::new(organization).expect("an organization id");
    let credential = Credential::new(
        CredentialId::new(format!("credential-{}", principal.as_str())).expect("a credential id"),
        principal.clone(),
        organization.clone(),
        AudienceId::new(GATEWAY).expect("an audience id"),
        NOW,
        NOW * 2,
        grants,
    )
    .expect("a valid credential");
    let issued = credential
        .issued(IssuanceCause::AdminIssue, Initiator::LocalOperator)
        .expect("a valid issue");
    let origin = CredentialOrigin::restore(
        CredentialTransitionDto::record(&issued, 1, 1, None),
        &credential,
    )
    .expect("a matching origin");
    AccessSnapshot {
        origin,
        revocation: None,
        membership: Membership::new(
            MembershipId::new(format!("membership-{}", principal.as_str()))
                .expect("a membership id"),
            principal,
            organization,
            role,
            MembershipStatus::Active,
        ),
        credential,
        principal_kind: PrincipalKind::Human,
        standing: PersonStanding::Active,
        view_revision: None,
        revision: 1,
    }
}

pub struct SignedIn(Result<AccessSnapshot, AccessError>);

impl SignedIn {
    pub fn now(principal: &str, organization: &str, role: MembershipRole) -> Self {
        Self(Ok(snapshot(principal, organization, role, Vec::new())))
    }

    pub fn granted(
        principal: &str,
        gateway: &Resource,
        role: MembershipRole,
        grants: &[&str],
    ) -> Self {
        let grant = |name: &&str| {
            let action = Action::new(*name).expect("an action");
            Grant::new(action, gateway.clone())
        };
        let organization = gateway.organization_id().as_str();
        let grants = grants.iter().map(grant).collect();
        Self(Ok(snapshot(principal, organization, role, grants)))
    }

    pub fn unreadable(error: AccessError) -> Self {
        Self(Err(error))
    }
}

impl CredentialVerifier for SignedIn {
    fn verify<'a>(
        &'a self,
        _: &'a CredentialEvidence,
        _: &'a AudienceId,
    ) -> PortFuture<'a, VerifiedCredential> {
        Box::pin(async move {
            Ok(VerifiedCredential {
                credential_id: self.0.clone()?.credential.id().clone(),
                expires_at: None,
            })
        })
    }
}

impl AccessReader for SignedIn {
    fn read<'a>(&'a self, _: &'a CredentialId) -> PortFuture<'a, AccessSnapshot> {
        Box::pin(async move { self.0.clone() })
    }
}

impl Clock for SignedIn {
    fn unix_milliseconds(&self) -> u64 {
        NOW * 1000
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Question {
    pub connected: AuthenticatedSession,
    pub method: &'static str,
    pub frame: String,
    pub params: Value,
}

#[derive(Clone, Debug, Default)]
pub struct StandInGate {
    pub refuses: Option<NotAdmitted>,
    pub admits: Option<AdmittedAs>,
    pub session_now: Option<AuthenticatedSession>,
    pub breaks: bool,
    pub waits: Option<Arc<Semaphore>>,
    asked: Arc<Mutex<Vec<Question>>>,
}

impl StandInGate {
    pub fn asked(&self) -> Vec<Question> {
        read(&self.asked)
    }
}

#[async_trait]
impl Gate for StandInGate {
    async fn admit(
        &self,
        connected: &AuthenticatedSession,
        method: &'static str,
        frame: &str,
        params: &Value,
    ) -> Result<Allowed, NotAdmitted> {
        keep(
            &self.asked,
            &Question {
                connected: connected.clone(),
                method,
                frame: frame.to_owned(),
                params: params.clone(),
            },
        );
        assert!(!self.breaks, "the gate broke");
        if let Some(waits) = &self.waits {
            waits.acquire().await.expect("the gate opens").forget();
        }
        match self.refuses {
            Some(refused) => Err(refused),
            None => Ok(Allowed {
                session: self
                    .session_now
                    .clone()
                    .unwrap_or_else(|| connected.clone()),
                admitted_as: self.admits.clone().unwrap_or(AdmittedAs::Owner),
            }),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Told {
    Answer(Value),
    Refusal(Refusal),
}

#[derive(Clone, Copy, Debug)]
pub struct StandInWire {
    pub largest: usize,
}

impl Default for StandInWire {
    fn default() -> Self {
        Self {
            largest: usize::MAX,
        }
    }
}

impl Wire for StandInWire {
    type Message = Told;

    fn answer(&self, _: &str, answer: &Value) -> Option<Told> {
        (answer.to_string().len() <= self.largest).then(|| Told::Answer(answer.clone()))
    }

    fn refusal(&self, _: &str, refusal: Refusal) -> Told {
        Told::Refusal(refusal)
    }
}

#[derive(Clone, Debug, Default)]
pub struct KeptEnds {
    ends: Arc<Mutex<Vec<End>>>,
    late: Arc<Mutex<Vec<End>>>,
}

impl KeptEnds {
    pub fn ends(&self) -> Vec<End> {
        read(&self.ends)
    }

    pub fn late(&self) -> Vec<End> {
        read(&self.late)
    }
}

fn read<T: Clone>(kept: &Mutex<Vec<T>>) -> Vec<T> {
    kept.lock().unwrap_or_else(PoisonError::into_inner).clone()
}

fn keep<T: Clone>(kept: &Mutex<Vec<T>>, one: &T) {
    kept.lock()
        .unwrap_or_else(PoisonError::into_inner)
        .push(one.clone());
}

impl Ends for KeptEnds {
    fn ended(&self, end: &End) {
        keep(&self.ends, end);
    }

    fn ended_late(&self, end: &End) {
        keep(&self.late, end);
    }
}

pub struct StandInConnection {
    id: ConnectionId,
    line: Arc<Line>,
}

struct Line {
    room: Semaphore,
    told: Mutex<VecDeque<Event>>,
}

impl StandInConnection {
    pub fn with_room_for(events: usize, ids: &ConnectionIds) -> Self {
        Self {
            id: ids.next(),
            line: Arc::new(Line {
                room: Semaphore::new(events),
                told: Mutex::default(),
            }),
        }
    }

    pub fn id(&self) -> ConnectionId {
        self.id
    }

    pub fn opened(&self, principal: &str, organization: &str) -> Opened {
        Opened {
            id: self.id,
            organization: OrganizationId::new(organization).expect("an organization id"),
            principal: PrincipalId::new(principal).expect("a principal id"),
            credential: CredentialId::new("credential").expect("a credential id"),
            tell: self.line.clone(),
        }
    }

    pub fn write(&self) -> Option<Event> {
        let written = self.line.told().pop_front()?;
        self.line.room.add_permits(1);
        Some(written)
    }

    pub fn end(&self) {
        self.line.room.close();
        self.line.told().clear();
    }
}

impl Line {
    fn told(&self) -> MutexGuard<'_, VecDeque<Event>> {
        self.told.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[async_trait]
impl Tell for Line {
    async fn tell(&self, event: Event) -> Result<(), ConnectionGone> {
        let room = self.room.acquire().await.map_err(|_| ConnectionGone)?;
        room.forget();
        let mut told = self.told();
        if self.room.is_closed() {
            return Err(ConnectionGone);
        }
        told.push_back(event);
        Ok(())
    }
}

impl Drop for StandInConnection {
    fn drop(&mut self) {
        self.end();
    }
}

#[async_trait]
impl LiveConnection for StandInConnection {
    fn tell(&self) -> Arc<dyn Tell> {
        self.line.clone()
    }

    async fn write(&self) -> Option<Event> {
        self.write()
    }

    async fn end(&self) {
        self.end();
    }
}

#[async_trait]
pub trait LiveConnection: Send + Sync {
    fn tell(&self) -> Arc<dyn Tell>;

    async fn write(&self) -> Option<Event>;

    async fn end(&self);
}

pub mod tell_contract {
    use std::sync::Arc;
    use std::time::Duration;

    use nessa_timer::clock;
    use serde_json::json;
    use tokio::task::JoinHandle;

    use super::LiveConnection;
    use crate::connection::{ConnectionGone, Event, Tell};

    const LONG_ENOUGH: Duration = Duration::from_millis(50);
    const MOST: u64 = 10_000;

    fn event(number: u64) -> Event {
        Event {
            name: "note.said",
            payload: json!({ "number": number }),
        }
    }

    async fn fill(tell: &Arc<dyn Tell>) -> (u64, JoinHandle<Result<(), ConnectionGone>>) {
        for number in 0..MOST {
            let tell = tell.clone();
            let mut told = tokio::spawn(async move { tell.tell(event(number)).await });
            match clock::timeout(LONG_ENOUGH, &mut told).await {
                Ok(told) => assert_eq!(told.expect("telling does not break"), Ok(())),
                Err(_) => return (number, told),
            }
        }
        panic!("a connection nobody reads took {MOST} events");
    }

    pub async fn a_full_connection_makes_its_area_wait(connection: &dyn LiveConnection) {
        let tell = connection.tell();
        let (waits, told) = fill(&tell).await;
        for number in 0..waits {
            assert_eq!(connection.write().await, Some(event(number)));
        }
        assert_eq!(told.await.expect("telling does not break"), Ok(()));
        assert_eq!(connection.write().await, Some(event(waits)));
    }

    pub async fn ends_while_waiting_for_room(connection: &dyn LiveConnection) {
        let tell = connection.tell();
        let (_, told) = fill(&tell).await;
        connection.end().await;
        assert_eq!(
            told.await.expect("telling does not break"),
            Err(ConnectionGone)
        );
    }

    pub async fn told_after_the_end(connection: &dyn LiveConnection) {
        let tell = connection.tell();
        connection.end().await;
        assert_eq!(tell.tell(event(1)).await, Err(ConnectionGone));
    }
}
