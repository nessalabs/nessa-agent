use std::sync::Arc;

use nessa_account_key::application::{Holding, Over, Session, SignedIn, StoreProblem};
use nessa_auth_ports::application::authorization::AuthorizeAction;
use nessa_auth_ports::application::session::AuthenticatedSession;
use nessa_auth_ports::{
    application::ports::AccessReader, application::ports::Clock, application::ports::Decision,
    application::ports::PolicyEvaluator,
};
use nessa_auth_ports::{domain::Action, domain::PrincipalId, domain::Resource};
use nessa_product_values::Method;

#[derive(Clone)]
pub struct ItsPerson {
    pub access: Arc<dyn AccessReader>,
    pub clock: Arc<dyn Clock>,
    pub policy: Arc<dyn PolicyEvaluator>,
    pub gateway: Resource,
}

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

impl ItsPerson {
    pub(super) async fn admits<M: Method>(
        &self,
        session: &AuthenticatedSession,
        signed_in: &SignedIn,
    ) -> Result<Arc<Holding>, Refusal> {
        let looked = signed_in.pass().await.map_err(|problem| match problem {
            StoreProblem::Locked => NotAdmitted::VaultLocked,
            _ => NotAdmitted::StorageUnavailable,
        })?;
        let Some(pass) = looked else {
            return Err(nobody_now(signed_in));
        };
        let person = pass.person().to_owned();
        let why = match self.is::<M>(session, person).await {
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

    pub(super) async fn is<M: Method>(
        &self,
        session: &AuthenticatedSession,
        person: String,
    ) -> Result<bool, NotAdmitted> {
        let Ok(person) = PrincipalId::new(person) else {
            return Ok(false);
        };
        let account = self.gateway.clone().with_account_person(person);
        let Some(action) = M::GRANT.and_then(|grant| Action::new(grant).ok()) else {
            return Ok(false);
        };
        let decided = AuthorizeAction {
            access: self.access.as_ref(),
            clock: self.clock.as_ref(),
            policy: self.policy.as_ref(),
        }
        .execute(session, &action, &account)
        .await;
        match decided {
            Ok(decision) => Ok(decision == Decision::Allow),
            Err(_) => Err(NotAdmitted::StorageUnavailable),
        }
    }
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
