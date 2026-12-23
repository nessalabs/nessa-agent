use std::sync::Arc;
use std::time::Duration;

use nessa_auth::application::authorization::AuthorizeAction;
use nessa_auth::application::ports::{
    AccessError, AccessRefusal, AccessSnapshot, Decision, SessionEvidence,
};
use nessa_auth::application::session::{
    AuthenticatedSession, EnterGuestSession, GuestCallFacts, GuestEntry, GuestRefusal,
    ReadCurrentSession, ResumeSession, ScopedAppSession, SessionEnd, GUEST_CREDENTIAL_PREFIX,
};
use nessa_auth::domain::pairing::DeviceKey;
use nessa_auth::domain::Action;
use nessa_protocol::product::generated::{action_for_method, ProductMethod};
use nessa_protocol::product_contract::generated::SessionCloseReason;
use nessa_timer::clock::timeout;

use crate::browser_session::application::{
    invalidation_reason, BrowserSessionVerifier, ReadBrowserSession,
};
use crate::browser_session::domain::value_objects::RemovalReason;
use crate::product::session_journal::SocketJournal;
use crate::product::state::ProductRouteState;
use crate::timer::clock;

/// Who a handshake signed in: a person's surface, an organization's guest,
/// or an installed app.
pub(super) enum Entered {
    Person(AuthenticatedSession),
    Guest(AuthenticatedSession, Box<SocketJournal>),
    App(Box<ScopedAppSession>),
}

/// What a session stands on now: the registry's credential, or a guest's
/// live statement held by the guest roster.
pub(in crate::product) enum Standing {
    Registry(Box<AccessSnapshot>),
    Guest { revision: u64 },
}

impl Standing {
    pub(super) fn revision(&self) -> u64 {
        match self {
            Self::Registry(snapshot) => snapshot.revision,
            Self::Guest { revision } => *revision,
        }
    }
}

pub(in crate::product) fn is_guest(session: &AuthenticatedSession) -> bool {
    session
        .context()
        .credential_id()
        .as_str()
        .starts_with(GUEST_CREDENTIAL_PREFIX)
}

pub(in crate::product) fn guest_admits(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    method: &str,
) -> Result<bool, AccessError> {
    let guests = state
        .accounts
        .guests
        .as_ref()
        .ok_or(AccessError::InvalidCredential)?;
    let active = guests
        .roster
        .current_by_credential(session.context().credential_id())
        .is_some();
    guests.calls.admits(&GuestCallFacts {
        guest: session.context().principal_id().as_str(),
        method,
        guest_method: ProductMethod::parse(method).is_some_and(ProductMethod::guest),
        active,
    })
}

pub(super) fn guest_changes(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
) -> Option<tokio::sync::watch::Receiver<u64>> {
    if !is_guest(session) {
        return None;
    }
    state
        .accounts
        .guests
        .as_ref()
        .map(|guests| guests.roster.changes())
}

pub(in crate::product) async fn expired(state: &ProductRouteState, session: &AuthenticatedSession) {
    while let Some(expires_at) = current_expiry(state, session) {
        let remaining = expires_at.saturating_sub(state.clock.unix_seconds());
        if remaining == 0 {
            return;
        }
        clock::sleep(Duration::from_secs(remaining.min(3600))).await;
    }
    std::future::pending::<()>().await;
}

pub(super) fn current_expiry(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
) -> Option<u64> {
    if !is_guest(session) {
        return session.expires_at();
    }
    Some(
        state
            .accounts
            .guests
            .as_ref()
            .and_then(|guests| {
                guests
                    .roster
                    .current_by_credential(session.context().credential_id())
            })
            .and_then(|current| current.identity().expires_at())
            .unwrap_or(0),
    )
}

pub(super) fn guest_current(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
) -> Result<(AuthenticatedSession, Standing), AccessError> {
    let guests = state
        .accounts
        .guests
        .as_ref()
        .ok_or(AccessError::InvalidCredential)?;
    let credential = session.context().credential_id();
    let current = guests
        .roster
        .current_by_credential(credential)
        .ok_or_else(|| match guests.roster.ended_by_credential(credential) {
            Some(
                SessionEnd::Unlinked
                | SessionEnd::Replaced
                | SessionEnd::HungUp
                | SessionEnd::OfferWithdrawn
                | SessionEnd::HomeLeft
                | SessionEnd::SharingOff
                | SessionEnd::SubjectGone,
            ) => AccessError::InactiveMembership,
            Some(
                SessionEnd::Closed
                | SessionEnd::Expired
                | SessionEnd::RefreshRefused
                | SessionEnd::ViewAged
                | SessionEnd::Restart,
            )
            | None => AccessError::CredentialExpired,
        })?;
    if current.principal() != session.context().principal_id() {
        return Err(AccessError::IdentityMismatch);
    }
    Ok((
        current.identity().clone(),
        Standing::Guest {
            revision: current.facts().registry_revision(),
        },
    ))
}

pub(super) async fn enter_guest(
    state: &ProductRouteState,
    proved: Option<DeviceKey>,
    credential: &str,
) -> Option<Result<(AuthenticatedSession, SocketJournal), AccessError>> {
    let guests = Arc::clone(state.accounts.guests.as_ref()?);
    let proved = proved?;
    let statement = nessa_auth::adapters::org_statement::open(credential).ok()?;
    state.conversation.service.as_ref()?;
    let Some(journal) = state.accounts.sessions.clone() else {
        return Some(Err(AccessError::Unavailable));
    };
    let state = state.clone();
    let roster = Arc::clone(&guests.roster);
    let entered = roster
        .transact(move |transition| async move {
            let service = state
                .conversation
                .service
                .as_ref()
                .ok_or(GuestRefusal::Unavailable)?;
            let ticket = guests
                .roster
                .mint(&transition, &proved)
                .ok_or(GuestRefusal::Unavailable)?;
            let session = EnterGuestSession {
                links: &crate::product::org_link::ServiceLinks(service),
                clock: state.clock.as_ref(),
                this_gateway: &guests.this_gateway,
                organization: &guests.organization,
                audience: &state.audience,
                journal: journal.as_ref(),
                held: guests.roster.as_ref(),
            }
            .execute(&statement, &proved, GuestEntry::New(ticket.session()))
            .await?;
            let (slot, held) = guests.roster.hold(&transition, ticket, session);
            let identity = held.identity().clone();
            let journal = SocketJournal::guest(&state, guests, slot, identity.clone());
            Ok((identity, journal))
        })
        .await;
    Some(entered.map_err(|refusal| match refusal {
        GuestRefusal::Unavailable => AccessError::Unavailable,
        refusal => {
            tracing::info!(?refusal, "guest session refused");
            AccessError::InvalidCredential
        }
    }))
}

/// The one admission of an authenticated action, for a session whose
/// identity was just found current: the method's grant under current policy,
/// then browser presence. A request asks it once; a subscription asks it
/// before every batch it reads (`subscription::authorize_batch`).
pub(in crate::product) async fn admit_action(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    method: &str,
) -> Result<(), &'static str> {
    crate::product::owner_phone::admit_method(state, session, method).await?;
    let action_name = action_for_method(method).ok_or("unknown_method")?;
    admit_grant(state, session, action_name).await
}

/// [`admit_action`] for a grant named directly: `action_name` under current
/// policy, then browser presence. A paired session's Drive command asks it
/// for pairing's own grant (`read_access::admit_request`).
pub(in crate::product) async fn admit_grant(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    action_name: &str,
) -> Result<(), &'static str> {
    match authorize(state, session, action_name).await {
        Ok(Decision::Allow) => ensure_browser_session_present(state, session)
            .await
            .map_err(admission_code),
        Ok(Decision::Deny) => Err("forbidden"),
        Err(error) => Err(admission_code(error)),
    }
}

pub(in crate::product) async fn admit_now(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    method: &str,
) -> Result<AuthenticatedSession, &'static str> {
    let current = current_session_now(state, session).await?;
    if is_guest(&current) {
        return match guest_admits(state, &current, method) {
            Ok(true) => Ok(current),
            Ok(false) => Err("forbidden"),
            Err(_) => Err("temporarily_unavailable"),
        };
    }
    if !crate::product::read_access::admit_paired_read(state, &current, method).await? {
        admit_action(state, &current, method).await?;
    }
    Ok(current)
}

pub(in crate::product) async fn current_session_now(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
) -> Result<AuthenticatedSession, &'static str> {
    current_identity(state, session)
        .await
        .map(|(current, _)| current)
        .map_err(admission_code)
}

pub(super) async fn authorize(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    action_name: &str,
) -> Result<Decision, AccessError> {
    AuthorizeAction {
        access: state.access.as_ref(),
        clock: state.clock.as_ref(),
        policy: state.policy.as_ref(),
    }
    .execute(
        session,
        &Action::new(action_name).expect("static action is valid"),
        &state.gateway,
    )
    .await
}

#[cfg(test)]
pub(super) async fn current_snapshot(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
) -> Result<AccessSnapshot, AccessError> {
    match current_identity(state, session).await? {
        (_, Standing::Registry(snapshot)) => Ok(*snapshot),
        (_, Standing::Guest { .. }) => Err(AccessError::InvalidCredential),
    }
}

pub(in crate::product) async fn current_identity(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
) -> Result<(AuthenticatedSession, Standing), AccessError> {
    timeout(
        state.settings.handshake_timeout(),
        current_identity_inner(state, session),
    )
    .await
    .map_err(|_| AccessError::Unavailable)?
}

pub(super) async fn current_identity_inner(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
) -> Result<(AuthenticatedSession, Standing), AccessError> {
    if is_guest(session) {
        return guest_current(state, session);
    }
    if let Some(id) = &state.browser.session_id {
        let store = state
            .browser
            .sessions
            .as_ref()
            .ok_or(AccessError::InvalidCredential)?;
        let expected_origin = state
            .browser
            .session_origin
            .as_deref()
            .ok_or(AccessError::InvalidCredential)?;
        let retained = ReadBrowserSession {
            store: store.as_ref(),
        }
        .execute(id, state.clock.unix_seconds())
        .await?
        .filter(|session| session.origin() == expected_origin)
        .ok_or(AccessError::InvalidCredential)?;
        if retained.credential_id() != session.context().credential_id() {
            store
                .remove(
                    id.clone(),
                    state.clock.unix_seconds(),
                    RemovalReason::IdentityMismatch,
                    None,
                )
                .await?;
            return Err(AccessError::IdentityMismatch);
        }
        let evidence = SessionEvidence::new(id.as_bytes().to_vec())?;
        let verifier = BrowserSessionVerifier {
            store: store.as_ref(),
            expected_origin,
            served: &state.browser.served,
            now: state.clock.unix_seconds(),
        };
        match (ResumeSession {
            policy: state.policy.as_ref(),
            verifier: &verifier,
            access: state.access.as_ref(),
            clock: state.clock.as_ref(),
        })
        .execute(&evidence, &state.audience)
        .await
        {
            Ok((current, snapshot)) => {
                return Ok((current, Standing::Registry(Box::new(snapshot))))
            }
            Err(error) => {
                if let Some(reason) = invalidation_reason(error) {
                    store
                        .remove(id.clone(), state.clock.unix_seconds(), reason, None)
                        .await?;
                }
                return Err(error);
            }
        }
    }
    let snapshot = ReadCurrentSession {
        access: state.access.as_ref(),
        clock: state.clock.as_ref(),
    }
    .execute(session)
    .await?;
    nessa_auth::application::session::admit_session(state.policy.as_ref(), &snapshot)?;
    Ok((session.clone(), Standing::Registry(Box::new(snapshot))))
}

pub(super) async fn ensure_browser_session_present(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
) -> Result<(), AccessError> {
    let Some(id) = &state.browser.session_id else {
        return Ok(());
    };
    let store = state
        .browser
        .sessions
        .as_ref()
        .ok_or(AccessError::InvalidCredential)?;
    let retained = ReadBrowserSession {
        store: store.as_ref(),
    }
    .execute(id, state.clock.unix_seconds())
    .await?
    .ok_or(AccessError::InvalidCredential)?;
    if retained.credential_id() != session.context().credential_id() {
        store
            .remove(
                id.clone(),
                state.clock.unix_seconds(),
                RemovalReason::IdentityMismatch,
                None,
            )
            .await?;
        return Err(AccessError::IdentityMismatch);
    }
    Ok(())
}

pub(super) async fn current_session_error(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
) -> Option<AccessError> {
    current_identity(state, session).await.err()
}

/// The one mapping from an access error to how a live connection closes.
pub(in crate::product) fn close_reason(error: AccessError) -> SessionCloseReason {
    match error.refusal() {
        None => SessionCloseReason::TemporaryUnavailable,
        Some(AccessRefusal::CredentialRevoked) => SessionCloseReason::CredentialRevoked,
        Some(AccessRefusal::CredentialExpired) => SessionCloseReason::CredentialExpired,
        Some(
            AccessRefusal::InvalidCredential
            | AccessRefusal::Denied
            | AccessRefusal::InactiveMembership
            | AccessRefusal::IdentityMismatch,
        ) => SessionCloseReason::AuthorizationLost,
    }
}

pub(in crate::product) const fn admission_code(error: AccessError) -> &'static str {
    if error.is_momentary() {
        "temporarily_unavailable"
    } else {
        "unauthorized"
    }
}
