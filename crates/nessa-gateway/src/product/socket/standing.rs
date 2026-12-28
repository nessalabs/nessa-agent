use std::sync::Arc;
use std::time::Duration;

use crate::product::method_list::{action_for_method, ProductMethod};
use nessa_auth::application::authorization::AuthorizeAction;
use nessa_auth::domain::Action;
use nessa_auth::{
    application::ports::AccessError, application::ports::AccessRefusal,
    application::ports::AccessSnapshot, application::ports::Decision,
    application::ports::SessionEvidence,
};
use nessa_auth::{
    application::session::AuthenticatedSession, application::session::GuestCallFacts,
    application::session::GuestCallPolicy, application::session::ReadCurrentSession,
    application::session::ResumeSession, application::session::SessionEnd,
    application::session::GUEST_CREDENTIAL_PREFIX, application::session::VISITOR_CREDENTIAL_PREFIX,
};
use nessa_product_values::shapes::ConnectionCloseReason;
use nessa_timer::clock::timeout;

use crate::product::state::ProductRouteState;
use crate::product::visitor::VisitorSeat;
use crate::timer::clock;
use nessa_browser_sessions::application::{
    invalidation_reason, BrowserSessionVerifier, ReadBrowserSession,
};
use nessa_browser_sessions::domain::value_objects::RemovalReason;

pub(in crate::product) enum Standing {
    Registry(Box<AccessSnapshot>),
    Outside { revision: u64 },
}

impl Standing {
    pub(super) fn revision(&self) -> u64 {
        match self {
            Self::Registry(snapshot) => snapshot.revision,
            Self::Outside { revision } => *revision,
        }
    }
}

pub(in crate::product) fn is_outside(session: &AuthenticatedSession) -> bool {
    session
        .context()
        .credential_id()
        .as_str()
        .starts_with(GUEST_CREDENTIAL_PREFIX)
        || is_visitor(session)
}

pub(in crate::product) fn is_visitor(session: &AuthenticatedSession) -> bool {
    let credential = session.context().credential_id();
    credential.as_str().starts_with(VISITOR_CREDENTIAL_PREFIX)
}

fn visiting(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
) -> Result<Arc<VisitorSeat>, AccessError> {
    let visitors = state.accounts.visitor.as_ref();
    visitors
        .and_then(|visitors| visitors.seat(session.context().credential_id()))
        .ok_or(AccessError::CredentialExpired)
}

pub(in crate::product) fn outside_admits(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    method: &str,
) -> Result<bool, AccessError> {
    let asked = |calls: &dyn GuestCallPolicy, active| {
        calls.admits(&GuestCallFacts {
            guest: session.context().principal_id().as_str(),
            method,
            guest_method: ProductMethod::parse(method).is_some_and(ProductMethod::guest),
            active,
        })
    };
    if is_visitor(session) {
        let visitors = state.accounts.visitor.as_ref();
        let visitors = visitors.ok_or(AccessError::InvalidCredential)?;
        let seated = visiting(state, session).is_ok_and(|seat| seat.ended().is_none());
        return asked(visitors.calls.as_ref(), seated);
    }
    let guests = state
        .accounts
        .guests
        .as_ref()
        .ok_or(AccessError::InvalidCredential)?;
    let active = guests
        .roster
        .current_by_credential(session.context().credential_id())
        .is_some();
    asked(guests.calls.as_ref(), active)
}

pub(super) enum OutsideChanges {
    Guests(tokio::sync::watch::Receiver<u64>),
    Visitor(tokio::sync::watch::Receiver<Option<SessionEnd>>),
}

impl OutsideChanges {
    pub(super) async fn changed(&mut self) -> Result<(), tokio::sync::watch::error::RecvError> {
        match self {
            Self::Guests(roster) => roster.changed().await,
            Self::Visitor(end) => end.changed().await,
        }
    }
}

pub(super) fn outside_changes(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
) -> Option<OutsideChanges> {
    if is_visitor(session) {
        let seat = visiting(state, session).ok()?;
        return Some(OutsideChanges::Visitor(seat.end_watch()));
    }
    if !is_outside(session) {
        return None;
    }
    state
        .accounts
        .guests
        .as_ref()
        .map(|guests| OutsideChanges::Guests(guests.roster.changes()))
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
    if is_visitor(session) {
        return None;
    }
    if !is_outside(session) {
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

fn ended_as(end: Option<SessionEnd>) -> AccessError {
    match end {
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
    }
}

async fn visitor_current(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    method: Option<&str>,
) -> Result<(AuthenticatedSession, Standing), AccessError> {
    let seat = visiting(state, session)?;
    let current = seat
        .current(state, method)
        .await
        .map_err(|()| ended_as(seat.ended()))?;
    Ok((
        current.identity,
        Standing::Outside {
            revision: current.claim.registry_revision,
        },
    ))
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
        .ok_or_else(|| ended_as(guests.roster.ended_by_credential(credential)))?;
    if current.principal() != session.context().principal_id() {
        return Err(AccessError::IdentityMismatch);
    }
    Ok((
        current.identity().clone(),
        Standing::Outside {
            revision: current.facts().registry_revision(),
        },
    ))
}

pub(in crate::product) async fn admit_action(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    method: &str,
) -> Result<(), &'static str> {
    crate::product::owner_phone::admit_method(state, session, method).await?;
    let action_name = action_for_method(method).ok_or("not_supported")?;
    admit_grant(state, session, action_name).await
}

pub async fn admit_grant(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    action_name: &str,
) -> Result<(), &'static str> {
    match authorize(state, session, action_name).await {
        Ok(Decision::Allow) => ensure_browser_session_present(state, session)
            .await
            .map_err(admission_code),
        Ok(Decision::Deny) => Err("not_allowed"),
        Err(error) => Err(admission_code(error)),
    }
}

pub async fn admit_now(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    method: &str,
) -> Result<AuthenticatedSession, &'static str> {
    let current = current_session_now(state, session).await?;
    if is_outside(&current) {
        return match outside_admits(state, &current, method) {
            Ok(true) => Ok(current),
            Ok(false) => Err("not_allowed"),
            Err(_) => Err("busy"),
        };
    }
    let phone = crate::product::owner_phone::admit_method(state, &current, method).await?;
    if phone.is_some()
        || !crate::product::read_access::admit_paired_read(state, &current, method).await?
    {
        admit_grant(
            state,
            &current,
            action_for_method(method).ok_or("not_supported")?,
        )
        .await?;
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
        (_, Standing::Outside { .. }) => Err(AccessError::InvalidCredential),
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

pub(in crate::product) async fn calling_identity(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    method: &str,
) -> Result<(AuthenticatedSession, Standing), AccessError> {
    if !is_visitor(session) {
        return current_identity(state, session).await;
    }
    let calling = visitor_current(state, session, Some(method));
    let limit = state.settings.handshake_timeout();
    let called = timeout(limit, calling).await;
    called.map_err(|_| AccessError::Unavailable)?
}

pub(super) async fn current_identity_inner(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
) -> Result<(AuthenticatedSession, Standing), AccessError> {
    if is_visitor(session) {
        return visitor_current(state, session, None).await;
    }
    if is_outside(session) {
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
    method: Option<String>,
) -> Option<AccessError> {
    let current = match method {
        Some(method) => calling_identity(state, session, &method).await,
        None => current_identity(state, session).await,
    };
    current.err()
}

pub(in crate::product) fn close_reason(error: AccessError) -> ConnectionCloseReason {
    match error.refusal() {
        None => ConnectionCloseReason::TemporaryUnavailable,
        Some(AccessRefusal::CredentialRevoked) => ConnectionCloseReason::CredentialRevoked,
        Some(AccessRefusal::CredentialExpired) => ConnectionCloseReason::CredentialExpired,
        Some(
            AccessRefusal::InvalidCredential
            | AccessRefusal::Denied
            | AccessRefusal::InactiveMembership
            | AccessRefusal::IdentityMismatch,
        ) => ConnectionCloseReason::AuthorizationLost,
    }
}

pub const fn admission_code(error: AccessError) -> &'static str {
    if error.is_momentary() {
        "busy"
    } else {
        "not_signed_in"
    }
}
