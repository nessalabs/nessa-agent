mod admin;
mod cedar;
mod directory;
mod joining;
mod prepared;
mod reads;
mod refusals;

use std::sync::Arc;

use async_trait::async_trait;
use nessa_auth::application::ports::{AccessReader, Clock};
use nessa_auth::application::session::ReadCurrentSession;
use nessa_auth::domain::MembershipRole;
use nessa_contract_people::methods::{
    EnterpriseCreateInvite, EnterpriseGet, EnterpriseGetInvite, EnterpriseGetWaitingInvite,
    EnterpriseJoin, EnterpriseLeave, EnterpriseListAdmins, EnterpriseListInvites,
    EnterpriseListPeople, EnterpriseListTeams, EnterprisePrepareChange,
    EnterpriseRemoveOrganization, EnterpriseRemovePerson, EnterpriseRenamePerson,
    EnterpriseRenewLink, EnterpriseRestorePerson, EnterpriseRevokeInvite, EnterpriseSearchPeople,
    EnterpriseSetAdmins, EnterpriseSetIdentity, EnterpriseSetPolicy, EnterpriseSuspendPerson,
};
use nessa_enterprise::domain::EnterpriseView;
use nessa_enterprise::link::application::LinkedOrganization;
use nessa_gateway_frame::{Caller, Refused, Routes};
use nessa_product_values::SharedRefusal;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct InviteListPolicyUnavailable;

pub(crate) struct InviteListFacts<'a> {
    pub(crate) principal: &'a str,
    pub(crate) organization: &'a str,
    pub(crate) role: MembershipRole,
    pub(crate) of_one: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct InviteListDecision {
    pub(crate) allowed: bool,
    pub(crate) policies: Vec<String>,
}

pub(crate) trait InviteListPolicyEvaluator: Send + Sync {
    fn may_list_invites(
        &self,
        facts: &InviteListFacts<'_>,
    ) -> Result<InviteListDecision, InviteListPolicyUnavailable>;
}

fn local_invite_policy() -> Result<cedar::CedarInviteListPolicy, InviteListPolicyUnavailable> {
    cedar::CedarInviteListPolicy::new()
}

#[async_trait]
pub trait WaitingInvite: Send + Sync {
    async fn token(&self) -> Option<String>;
    async fn used(&self, token: &str);
}

pub struct EnterpriseArea {
    pub linked: Option<Arc<LinkedOrganization>>,
    pub waiting: Option<Arc<dyn WaitingInvite>>,
    pub access: Arc<dyn AccessReader>,
    pub clock: Arc<dyn Clock>,
}

impl EnterpriseArea {
    pub fn routes(self) -> Routes {
        let area = Arc::new(self);
        Routes::new()
            .on::<EnterpriseGet, _>(&area)
            .on::<EnterpriseLeave, _>(&area)
            .on::<EnterpriseGetInvite, _>(&area)
            .on::<EnterpriseGetWaitingInvite, _>(&area)
            .on::<EnterpriseJoin, _>(&area)
            .on::<EnterpriseRenewLink, _>(&area)
            .on::<EnterpriseListInvites, _>(&area)
            .on::<EnterpriseListAdmins, _>(&area)
            .on::<EnterprisePrepareChange, _>(&area)
            .on::<EnterpriseCreateInvite, _>(&area)
            .on::<EnterpriseRevokeInvite, _>(&area)
            .on::<EnterpriseRemoveOrganization, _>(&area)
            .on::<EnterpriseSetPolicy, _>(&area)
            .on::<EnterpriseSetIdentity, _>(&area)
            .on::<EnterpriseSetAdmins, _>(&area)
            .on::<EnterpriseRenamePerson, _>(&area)
            .on::<EnterpriseSuspendPerson, _>(&area)
            .on::<EnterpriseRemovePerson, _>(&area)
            .on::<EnterpriseRestorePerson, _>(&area)
            .on::<EnterpriseListPeople, _>(&area)
            .on::<EnterpriseSearchPeople, _>(&area)
            .on::<EnterpriseListTeams, _>(&area)
    }

    fn linked<E>(&self) -> Result<&LinkedOrganization, Refused<E>> {
        let linked = self.linked.as_deref();
        linked.ok_or(Refused::Shared(SharedRefusal::NotSupported))
    }

    async fn current_role<E>(&self, caller: &Caller) -> Result<MembershipRole, Refused<E>> {
        let read = ReadCurrentSession {
            access: self.access.as_ref(),
            clock: self.clock.as_ref(),
        };
        match read.execute(caller.session()).await {
            Ok(now) => Ok(now.membership.role()),
            Err(error) if error.is_momentary() => Err(Refused::Shared(SharedRefusal::Unavailable)),
            Err(_) => Err(Refused::Shared(SharedRefusal::NotAllowed)),
        }
    }

    async fn may_list_local_invites<E>(
        &self,
        caller: &Caller,
        of_one: bool,
    ) -> Result<bool, Refused<E>> {
        let role = self.current_role(caller).await?;
        let policy =
            local_invite_policy().map_err(|_| Refused::Shared(SharedRefusal::Unavailable))?;
        let decision = policy
            .may_list_invites(&InviteListFacts {
                principal: caller.principal().as_str(),
                organization: caller.organization().as_str(),
                role,
                of_one,
            })
            .map_err(|_| Refused::Shared(SharedRefusal::Unavailable))?;
        if !decision.allowed {
            tracing::debug!(
                policies = ?decision.policies,
                "local enterprise invite listing denied by Cedar policy"
            );
        }
        Ok(decision.allowed)
    }
}

fn view_of<E>(linked: &LinkedOrganization) -> Result<EnterpriseView, Refused<E>> {
    let view = linked.link.cache().held();
    view.ok_or(Refused::Shared(SharedRefusal::Unavailable))
}

fn well_formed<T, E>(value: Option<T>) -> Result<T, Refused<E>> {
    value.ok_or(Refused::Shared(SharedRefusal::InvalidRequest))
}
