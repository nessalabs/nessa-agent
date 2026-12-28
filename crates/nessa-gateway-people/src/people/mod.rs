mod changes;
mod reads;
mod refusals;

use std::sync::Arc;

use nessa_auth::application::people_admin::PersonAdmin;
use nessa_auth::application::ports::Clock;
use nessa_auth::{application::hosted_people::HostedAct, application::hosted_people::HostedPeople};
use nessa_auth::{
    application::identity_verifier::ExternalRole, application::identity_verifier::MembershipSource,
};
use nessa_contract_people::methods::{
    InvitesCreate, InvitesList, InvitesRevoke, OrganizationGetMembershipSource, PeopleRemove,
    PeopleRename, PeopleRestore, PeopleSetRole,
};
use nessa_contract_people::shapes::MembershipRole;
use nessa_gateway_frame::{Caller, Refused, Routes};

use refusals::FromRoster;

pub struct Roster {
    pub people: Arc<dyn HostedPeople>,
    pub source: MembershipSource,
    pub epoch: u64,
}

pub struct PeopleArea {
    pub names: Arc<dyn PersonAdmin>,
    pub roster: Option<Roster>,
    pub clock: Arc<dyn Clock>,
}

impl PeopleArea {
    pub fn routes(self) -> Routes {
        let area = Arc::new(self);
        Routes::new()
            .on::<PeopleRename, _>(&area)
            .on::<OrganizationGetMembershipSource, _>(&area)
            .on::<InvitesCreate, _>(&area)
            .on::<InvitesList, _>(&area)
            .on::<InvitesRevoke, _>(&area)
            .on::<PeopleRemove, _>(&area)
            .on::<PeopleRestore, _>(&area)
            .on::<PeopleSetRole, _>(&area)
    }

    fn roster<E: FromRoster>(
        &self,
        caller: &Caller,
    ) -> Result<(&dyn HostedPeople, HostedAct), Refused<E>> {
        let roster = self.roster.as_ref();
        let roster = roster.ok_or(Refused::Because(E::MANAGED_BY_PROVIDER))?;
        let act = HostedAct {
            by: caller.principal().clone(),
            epoch: roster.epoch,
            at: self.clock.unix_seconds(),
            source: roster.source,
        };
        Ok((roster.people.as_ref(), act))
    }
}

fn external_role(role: MembershipRole) -> ExternalRole {
    match role {
        MembershipRole::Admin => ExternalRole::Admin,
        MembershipRole::Member => ExternalRole::Member,
    }
}

fn wire_role(role: ExternalRole) -> MembershipRole {
    match role {
        ExternalRole::Admin => MembershipRole::Admin,
        ExternalRole::Member => MembershipRole::Member,
    }
}
