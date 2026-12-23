use std::sync::Arc;

use nessa_account_key::application::{Holding, Over, Session, SignedIn, StoreProblem};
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
    SigningOut,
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
) -> Result<Arc<Holding>, Refusal> {
    let looked = signed_in.pass().await.map_err(|problem| match problem {
        StoreProblem::Locked => NotAdmitted::VaultLocked,
        _ => NotAdmitted::StorageUnavailable,
    })?;
    let Some(pass) = looked else {
        return Err(nobody_now(signed_in));
    };
    let person = pass.person().to_owned();
    let why = match is_its_person(state, session, person, action).await {
        Ok(true) => match pass.holds() {
            Ok(holding) => return Ok(holding),
            Err(Over::VaultLocked) => NotAdmitted::VaultLocked,
            Err(Over::SignedOut) => NotAdmitted::SigningOut,
        },
        Ok(false) => NotAdmitted::SomebodyElses,
        Err(why) => why,
    };
    let of = Some(pass.session().clone());
    Err(Refusal { why, of })
}

fn nobody_now(signed_in: &SignedIn) -> Refusal {
    if signed_in.is_ending() {
        let of = signed_in.whose_is_ending();
        let why = NotAdmitted::SigningOut;
        Refusal { why, of }
    } else {
        NotAdmitted::NobodySignedIn.into()
    }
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
