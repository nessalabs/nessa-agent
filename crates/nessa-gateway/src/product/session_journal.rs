use super::state::{GuestRoutes, ProductRouteState};
use super::visitor::VisitorRuntime;
use crate::conversation::application::LendsSteady;
use crate::guest_bridge::application::BridgeEnd;
use nessa_auth::{
    adapters::guest_roster::GuestSlot,
    application::{
        ports::{AccessError, AccessRefusal},
        session::{
            AgentAsk, AppRecordFacts, AuthenticatedSession, RefusedSignIn, ScopedAppSession,
            SessionEnd, SessionEvent, SessionJournal, SessionKind, SessionRecord,
        },
    },
    domain::PrincipalId,
};
use nessa_auth_pairing::domain::pairing::DeviceKey;
use nessa_deployment::TermTasks;
use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, OnceLock};
use tokio::sync::{oneshot, watch};

pub(super) struct SocketJournal {
    journal: Option<Arc<dyn SessionJournal>>,
    tasks: Arc<TermTasks>,
    kind: SessionKind,
    session: String,
    identity: AuthenticatedSession,
    guest: Option<(Arc<GuestRoutes>, GuestSlot)>,
    visitor: Option<Visiting>,
    bridge: OnceLock<DeviceKey>,
    lease: OnceLock<watch::Receiver<Option<BridgeEnd>>>,
    asked_by: Option<AgentsUse>,
}

struct Visiting {
    visitors: Arc<VisitorRuntime>,
    closing: watch::Receiver<bool>,
}

pub(super) struct AgentsUse {
    pub(super) ask: AgentAsk,
    pub(super) may_go_on: Box<dyn Fn() -> MayGoOn + Send + Sync>,
    pub(super) goes_ahead: Box<dyn Fn() + Send + Sync>,
}

pub(super) type MayGoOn =
    Pin<Box<dyn Future<Output = Result<Option<LendsSteady>, &'static str>> + Send>>;

impl SocketJournal {
    pub(super) fn guest(
        state: &ProductRouteState,
        guests: Arc<GuestRoutes>,
        slot: GuestSlot,
        identity: AuthenticatedSession,
    ) -> Self {
        Self {
            journal: state.accounts.sessions.clone(),
            tasks: state.tasks.clone(),
            kind: SessionKind::Guest,
            session: identity.context().credential_id().as_str().to_owned(),
            identity,
            guest: Some((guests, slot)),
            visitor: None,
            bridge: OnceLock::new(),
            lease: OnceLock::new(),
            asked_by: None,
        }
    }

    pub(super) fn visitor(
        state: &ProductRouteState,
        visitors: Arc<VisitorRuntime>,
        identity: AuthenticatedSession,
    ) -> Self {
        let closing = state.closing.subscribe();
        Self {
            journal: None,
            tasks: state.tasks.clone(),
            kind: SessionKind::Visitor,
            session: identity.context().credential_id().as_str().to_owned(),
            identity,
            guest: None,
            visitor: Some(Visiting { visitors, closing }),
            bridge: OnceLock::new(),
            lease: OnceLock::new(),
            asked_by: None,
        }
    }

    pub(super) fn lent(
        state: &ProductRouteState,
        kind: SessionKind,
        identity: AuthenticatedSession,
        asked_by: AgentsUse,
    ) -> Self {
        Self {
            journal: state.accounts.sessions.clone(),
            tasks: state.tasks.clone(),
            kind,
            session: uuid::Uuid::new_v4().to_string(),
            identity,
            guest: None,
            visitor: None,
            bridge: OnceLock::new(),
            lease: OnceLock::new(),
            asked_by: Some(asked_by),
        }
    }

    pub(super) fn for_an_agent(&self) -> bool {
        self.asked_by.is_some()
    }

    pub(super) async fn may_go_on(&self) -> Result<Option<LendsSteady>, &'static str> {
        match &self.asked_by {
            Some(used) => (used.may_go_on)().await,
            None => Ok(None),
        }
    }

    pub(super) fn goes_ahead(&self) {
        if let Some(used) = &self.asked_by {
            (used.goes_ahead)();
        }
    }

    pub(super) async fn enter(
        state: &ProductRouteState,
        kind: SessionKind,
        identity: AuthenticatedSession,
    ) -> Result<Self, AccessError> {
        let mut entered = Self {
            journal: None,
            tasks: state.tasks.clone(),
            kind,
            session: uuid::Uuid::new_v4().to_string(),
            identity,
            guest: None,
            visitor: None,
            bridge: OnceLock::new(),
            lease: OnceLock::new(),
            asked_by: None,
        };
        let Some(journal) = state.accounts.sessions.clone() else {
            return Ok(entered);
        };
        let (reply, result) = oneshot::channel();
        state.tasks.spawn_future(async move {
            let record = SessionRecord::of(
                SessionEvent::Entered,
                entered.kind,
                &entered.session,
                &entered.identity,
            );
            let outcome = match journal.record(record).await {
                Ok(()) => {
                    entered.journal = Some(journal);
                    Ok(entered)
                }
                Err(error) => Err(error),
            };
            let _ = reply.send(outcome);
        });
        result.await.unwrap_or(Err(AccessError::Unavailable))
    }

    fn asked_by(&self) -> Option<AgentAsk> {
        self.asked_by.as_ref().map(|used| used.ask.clone())
    }

    pub(super) async fn allowed_for_an_agent(
        &self,
        method: &str,
        target: Option<String>,
    ) -> Result<(), AccessError> {
        let Some(journal) = &self.journal else {
            return Ok(());
        };
        let record = SessionRecord {
            method: Some(method.to_owned()),
            target,
            asked_by: self.asked_by(),
            ..SessionRecord::of(
                SessionEvent::Allowed,
                self.kind,
                &self.session,
                &self.identity,
            )
        };
        journal.record(record).await
    }

    pub(super) fn denied(
        &self,
        current: &AuthenticatedSession,
        method: &str,
        target: Option<String>,
    ) {
        if let Some(visiting) = &self.visitor {
            let visitors = visiting.visitors.clone();
            if let Some(seat) = visitors.seat(self.identity.context().credential_id()) {
                let method = method.to_owned();
                self.tasks
                    .spawn_future(async move { visitors.forbidden(&seat, &method).await });
            }
            return;
        }
        let Some(journal) = self.journal.clone() else {
            return;
        };
        let record = SessionRecord {
            bridge: self.bridge.get().copied(),
            target,
            asked_by: self.asked_by(),
            ..SessionRecord::denied(self.kind, &self.session, current, method)
        };
        spawn_record(journal, record);
    }

    pub(super) fn denied_to_app(
        &self,
        app: &ScopedAppSession,
        method: &str,
        target: Option<String>,
    ) {
        let Some(journal) = self.journal.clone() else {
            return;
        };
        spawn_record(
            journal,
            self.app_call(SessionEvent::Denied, app, method, target),
        );
    }

    pub(super) async fn allowed_to_app(
        &self,
        app: &ScopedAppSession,
        method: &str,
        target: Option<String>,
    ) -> Result<(), AccessError> {
        match &self.journal {
            Some(journal) => {
                journal
                    .record(self.app_call(SessionEvent::Allowed, app, method, target))
                    .await
            }
            None => Ok(()),
        }
    }

    fn app_call(
        &self,
        event: SessionEvent,
        app: &ScopedAppSession,
        method: &str,
        target: Option<String>,
    ) -> SessionRecord {
        SessionRecord {
            method: Some(method.to_owned()),
            target,
            asked_by: self.asked_by(),
            app: Some(AppRecordFacts {
                acts_for: app.binding().person().clone(),
            }),
            ..SessionRecord::of(event, self.kind, &self.session, app.app_identity())
        }
    }

    pub(super) fn bridging(&self, gateway: DeviceKey) {
        let _ = self.bridge.set(gateway);
    }

    pub(super) fn ends_with(&self, lease: watch::Receiver<Option<BridgeEnd>>) {
        let _ = self.lease.set(lease);
    }

    fn end(&self) -> (SessionEnd, Option<PrincipalId>) {
        let ended = self.lease.get().and_then(|lease| lease.borrow().clone());
        match ended {
            None => (SessionEnd::Closed, None),
            Some(BridgeEnd::Replaced) => (SessionEnd::Replaced, None),
            Some(BridgeEnd::Unlinked) => (SessionEnd::Unlinked, None),
            Some(BridgeEnd::RefreshRefused) => (SessionEnd::RefreshRefused, None),
            Some(BridgeEnd::HungUp { by }) => (SessionEnd::HungUp, Some(by)),
        }
    }
}

impl Drop for SocketJournal {
    fn drop(&mut self) {
        let journal = self.journal.take();
        let guest = self.guest.take();
        if let Some(Visiting { visitors, closing }) = self.visitor.take() {
            let credential = self.identity.context().credential_id().clone();
            let end = match *closing.borrow() {
                true => SessionEnd::Restart,
                false => SessionEnd::Closed,
            };
            if let Ok(runtime) = tokio::runtime::Handle::try_current() {
                runtime.spawn(async move { visitors.leave(&credential, end).await });
            }
            return;
        }
        if journal.is_none() && guest.is_none() {
            return;
        }
        let Ok(runtime) = tokio::runtime::Handle::try_current() else {
            return;
        };
        let (end, initiator) = self.end();
        let ended = SessionRecord {
            initiator,
            bridge: self.bridge.get().copied(),
            ..SessionRecord::of(
                SessionEvent::Ended(end),
                self.kind,
                &self.session,
                &self.identity,
            )
        };
        runtime.spawn(async move {
            let ended = match guest {
                None => Some(ended),
                Some((guests, slot)) => {
                    let roster = Arc::clone(&guests.roster);
                    guests
                        .roster
                        .transact(
                            move |transition| async move { roster.release(&transition, &slot) },
                        )
                        .await
                        .map(|released| SessionRecord {
                            initiator: released.initiator,
                            ..SessionRecord::of_guest(
                                SessionEvent::Ended(released.end),
                                &released.session,
                            )
                        })
                }
            };
            if let (Some(journal), Some(ended)) = (journal, ended) {
                if journal.record(ended).await.is_err() {
                    tracing::warn!("session end was not journaled");
                }
            }
        });
    }
}

pub(super) fn refused_sign_in(state: &ProductRouteState, refused: &RefusedSignIn) {
    let (Some(journal), Some(credential), Some(code)) = (
        state.accounts.sessions.clone(),
        refused.credential.clone(),
        refusal_code(refused.error),
    ) else {
        return;
    };
    spawn_record(
        journal,
        SessionRecord {
            event: SessionEvent::Refused(code),
            kind: SessionKind::Person,
            session: uuid::Uuid::new_v4().to_string(),
            credential: Some(credential),
            principal: refused.principal.clone(),
            organization: None,
            initiator: None,
            method: None,
            target: None,
            asked_by: None,
            guest: None,
            visitor: None,
            bridge: None,
            app: None,
        },
    );
}

pub(super) fn refused_app(state: &ProductRouteState, app: &ScopedAppSession, code: &'static str) {
    let Some(journal) = state.accounts.sessions.clone() else {
        return;
    };
    spawn_record(
        journal,
        SessionRecord::of(
            SessionEvent::Refused(code),
            SessionKind::App,
            &uuid::Uuid::new_v4().to_string(),
            app.app_identity(),
        ),
    );
}

const fn refusal_code(error: AccessError) -> Option<&'static str> {
    let Some(refusal) = error.refusal() else {
        return None;
    };
    Some(match refusal {
        AccessRefusal::InvalidCredential => "invalid_credential",
        AccessRefusal::Denied => "denied",
        AccessRefusal::CredentialRevoked => "credential_revoked",
        AccessRefusal::CredentialExpired => "credential_expired",
        AccessRefusal::InactiveMembership => "inactive_membership",
        AccessRefusal::IdentityMismatch => "identity_mismatch",
    })
}

fn spawn_record(journal: Arc<dyn SessionJournal>, record: SessionRecord) {
    let Ok(runtime) = tokio::runtime::Handle::try_current() else {
        return;
    };
    runtime.spawn(async move {
        if journal.record(record).await.is_err() {
            tracing::warn!("session event was not journaled");
        }
    });
}
