use super::state::{GuestRoutes, ProductRouteState};
use nessa_auth::adapters::guest_roster::GuestSlot;
use nessa_auth::application::ports::AccessError;
use nessa_auth::application::session::{
    AuthenticatedSession, RefusedSignIn, SessionEnd, SessionEvent, SessionJournal, SessionKind,
    SessionRecord,
};
use std::sync::Arc;

pub(super) struct SocketJournal {
    journal: Option<Arc<dyn SessionJournal>>,
    kind: SessionKind,
    session: String,
    identity: AuthenticatedSession,
    guest: Option<(Arc<GuestRoutes>, GuestSlot)>,
}

impl SocketJournal {
    pub(super) fn guest(
        state: &ProductRouteState,
        guests: Arc<GuestRoutes>,
        slot: GuestSlot,
        identity: AuthenticatedSession,
    ) -> Self {
        Self {
            journal: state.accounts.sessions.clone(),
            kind: SessionKind::Guest,
            session: identity.context().credential_id().as_str().to_owned(),
            identity,
            guest: Some((guests, slot)),
        }
    }

    pub(super) async fn enter(
        state: &ProductRouteState,
        kind: SessionKind,
        identity: AuthenticatedSession,
    ) -> Result<Self, AccessError> {
        let mut entered = Self {
            journal: None,
            kind,
            session: uuid::Uuid::new_v4().to_string(),
            identity,
            guest: None,
        };
        let Some(journal) = state.accounts.sessions.clone() else {
            return Ok(entered);
        };
        tokio::spawn(async move {
            let record = SessionRecord::of(
                SessionEvent::Entered,
                entered.kind,
                &entered.session,
                &entered.identity,
            );
            journal.record(record).await?;
            entered.journal = Some(journal);
            Ok(entered)
        })
        .await
        .unwrap_or(Err(AccessError::Unavailable))
    }

    pub(super) fn denied(&self, current: &AuthenticatedSession, method: &str) {
        let Some(journal) = self.journal.clone() else {
            return;
        };
        let record = SessionRecord::denied(self.kind, &self.session, current, method);
        spawn_record(journal, record);
    }
}

impl Drop for SocketJournal {
    fn drop(&mut self) {
        let journal = self.journal.take();
        let guest = self.guest.take();
        if journal.is_none() && guest.is_none() {
            return;
        }
        let Ok(runtime) = tokio::runtime::Handle::try_current() else {
            return;
        };
        let ended = SessionRecord::of(
            SessionEvent::Ended(SessionEnd::Closed),
            self.kind,
            &self.session,
            &self.identity,
        );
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
            guest: None,
        },
    );
}

const fn refusal_code(error: AccessError) -> Option<&'static str> {
    match error {
        AccessError::InvalidCredential => Some("invalid_credential"),
        AccessError::Denied => Some("denied"),
        AccessError::CredentialRevoked => Some("credential_revoked"),
        AccessError::CredentialExpired => Some("credential_expired"),
        AccessError::InactiveMembership => Some("inactive_membership"),
        AccessError::IdentityMismatch => Some("identity_mismatch"),
        AccessError::StaleRevision | AccessError::Unavailable | AccessError::Unsupported => None,
    }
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
