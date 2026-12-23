use nessa_account_key::application::{Admitted, Session, SignedIn, StoreProblem};
use nessa_auth::application::authorization::AuthorizeAction;
use nessa_auth::application::ports::Decision;
use nessa_auth::application::session::AuthenticatedSession;
use nessa_auth::domain::{Action, PrincipalId};

use super::state::ProductRouteState;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum NotAdmitted {
    VaultLocked,
    StorageUnavailable,
    NobodySignedIn,
    SomebodyElses,
}

pub(super) struct Refusal {
    pub why: NotAdmitted,
    pub of: Option<Session>,
}

impl From<NotAdmitted> for Refusal {
    fn from(why: NotAdmitted) -> Self {
        Self { why, of: None }
    }
}

pub(super) enum Refused<Code> {
    Known(Code),
    SomebodyElses,
}

impl<Code> From<Code> for Refused<Code> {
    fn from(code: Code) -> Self {
        Self::Known(code)
    }
}

pub(super) async fn admits_its_person(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    signed_in: &SignedIn,
    action: &str,
) -> Result<Admitted, Refusal> {
    let looked = signed_in.look().await.map_err(|problem| match problem {
        StoreProblem::Locked => NotAdmitted::VaultLocked,
        _ => NotAdmitted::StorageUnavailable,
    })?;
    looked.ok_or(NotAdmitted::NobodySignedIn)?;
    let (sign_in, span) = signed_in
        .sign_in_and_span()
        .ok_or(NotAdmitted::StorageUnavailable)?;
    let why = match is_its_person(state, session, sign_in.person, action).await {
        Ok(true) if span.is_still(signed_in) => {
            let session = sign_in.session;
            return Ok(Admitted { session, span });
        }
        Ok(true) => NotAdmitted::NobodySignedIn,
        Ok(false) => NotAdmitted::SomebodyElses,
        Err(why) => why,
    };
    let of = Some(sign_in.session);
    Err(Refusal { why, of })
}

pub(super) async fn is_its_person(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    person: String,
    action: &str,
) -> Result<bool, NotAdmitted> {
    let Ok(person) = PrincipalId::new(person) else {
        return Ok(false);
    };
    let account = state.gateway.clone().with_account_person(person);
    let Ok(action) = Action::new(action) else {
        return Ok(false);
    };
    let decided = AuthorizeAction {
        access: state.access.as_ref(),
        clock: state.clock.as_ref(),
        policy: state.policy.as_ref(),
    }
    .execute(session, &action, &account)
    .await;
    match decided {
        Ok(decision) => Ok(decision == Decision::Allow),
        Err(_) => Err(NotAdmitted::StorageUnavailable),
    }
}
