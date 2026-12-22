use nessa_account_key::application::{SignInSpan, SignedIn, StoreProblem};
use nessa_auth::application::authorization::AuthorizeAction;
use nessa_auth::application::ports::Decision;
use nessa_auth::application::session::AuthenticatedSession;
use nessa_auth::domain::{Action, PrincipalId};

use super::state::ProductRouteState;

pub(super) enum Refusal {
    VaultLocked,
    StorageUnavailable,
    NobodySignedIn,
    SomebodyElses,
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
) -> Result<SignInSpan, Refusal> {
    let looked = signed_in.look().await.map_err(|problem| match problem {
        StoreProblem::Locked => Refusal::VaultLocked,
        _ => Refusal::StorageUnavailable,
    })?;
    looked.ok_or(Refusal::NobodySignedIn)?;
    let (sign_in, span) = signed_in
        .sign_in_and_span()
        .ok_or(Refusal::StorageUnavailable)?;
    let person = PrincipalId::new(sign_in.person).map_err(|_| Refusal::SomebodyElses)?;
    let account = state.gateway.clone().with_account_person(person);
    let action = Action::new(action).map_err(|_| Refusal::SomebodyElses)?;
    let decided = AuthorizeAction {
        access: state.access.as_ref(),
        clock: state.clock.as_ref(),
        policy: state.policy.as_ref(),
    }
    .execute(session, &action, &account)
    .await;
    match decided {
        Ok(Decision::Allow) if span.is_still(signed_in) => Ok(span),
        Ok(Decision::Allow) => Err(Refusal::NobodySignedIn),
        Ok(Decision::Deny) => Err(Refusal::SomebodyElses),
        Err(_) => Err(Refusal::StorageUnavailable),
    }
}
