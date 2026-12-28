use std::collections::BTreeSet;

use async_trait::async_trait;
use nessa_auth::{domain::OrganizationId, domain::PersonName};
use nessa_contract_people::methods::{EnterprisePrepareChange, EnterprisePrepareChangeError};
use nessa_contract_people::shapes::{
    EnterpriseIdentitySource, EnterpriseMembershipSource, EnterprisePrepareAdminPayload,
    EnterprisePrepareChangeParams, EnterprisePrepareChangeResult, OrganizationRule,
};
use nessa_enterprise::application::AdminChange;
use nessa_enterprise::domain::{
    AdminSet, ClientId, IdentitySource, InviteRef, Issuer, MembershipSource, Milliseconds, OrgName,
    OrgPolicy, PersonId,
};
use nessa_enterprise::link::publication::policy_of;
use nessa_gateway_frame::{Caller, Handle, Refused};
use nessa_product_values::SharedRefusal;

use super::{well_formed, EnterpriseArea};
use crate::org_policy::stored_rule;

#[async_trait]
impl Handle<EnterprisePrepareChange> for EnterpriseArea {
    async fn handle(
        &self,
        _: &Caller,
        params: EnterprisePrepareChangeParams,
    ) -> Result<EnterprisePrepareChangeResult, Refused<EnterprisePrepareChangeError>> {
        let change = well_formed(change_of(&params.method, params.params))?;
        let prepared = self.linked()?.prepare_admin(&change);
        let prepared = prepared.ok_or(Refused::Shared(SharedRefusal::Unavailable))?;
        Ok(EnterprisePrepareChangeResult {
            revision: prepared.expected_revision.get(),
            nonce: prepared.nonce,
            issuer: prepared.issuer,
            client_id: prepared.client_id,
        })
    }
}

pub(super) fn policy(rule: &OrganizationRule) -> OrgPolicy {
    policy_of(stored_rule(rule))
}

pub(super) fn identity_source(identity: EnterpriseIdentitySource) -> Option<IdentitySource> {
    Some(IdentitySource {
        issuer: Issuer::new(identity.issuer).ok()?,
        client: ClientId::new(identity.client).ok()?,
        membership: match identity.membership {
            EnterpriseMembershipSource::TokenClaim => MembershipSource::TokenClaim,
            EnterpriseMembershipSource::Roster => MembershipSource::Roster,
            EnterpriseMembershipSource::Feed => MembershipSource::Feed,
            EnterpriseMembershipSource::Listing => MembershipSource::Listing,
        },
    })
}

pub(super) fn admin_set(admins: Vec<String>) -> Option<AdminSet> {
    let people: Result<BTreeSet<_>, _> = admins.into_iter().map(PersonId::new).collect();
    AdminSet::new(people.ok()?).ok()
}

fn change_of(method: &str, mut given: EnterprisePrepareAdminPayload) -> Option<AdminChange> {
    let change = match method {
        "enterprise.createInvite" => AdminChange::Invite {
            organization_name: OrgName::new(given.organization_name.take()?).ok()?,
            expires_at_ms: Milliseconds::new(given.expires_at_ms.take()?).ok()?,
        },
        "enterprise.revokeInvite" => AdminChange::WithdrawInvite {
            invite: InviteRef::parse(&given.invite.take()?).ok()?,
        },
        "enterprise.removeOrganization" => AdminChange::RemoveOrg {
            organization: OrganizationId::new(given.organization.take()?).ok()?,
        },
        "enterprise.setPolicy" => AdminChange::SetPolicy {
            policy: policy(&given.policy.take()?),
        },
        "enterprise.setIdentity" => AdminChange::SetIdentity {
            identity: identity_source(given.identity.take()?)?,
        },
        "enterprise.setAdmins" => AdminChange::SetAdmins {
            admins: admin_set(given.admins.take()?)?,
        },
        "enterprise.renamePerson" => AdminChange::Rename {
            person: PersonId::new(given.person.take()?).ok()?,
            display_name: PersonName::new(given.display_name.take()?).ok()?,
        },
        "enterprise.suspendPerson" => AdminChange::Suspend {
            person: PersonId::new(given.person.take()?).ok()?,
        },
        "enterprise.removePerson" => AdminChange::Remove {
            person: PersonId::new(given.person.take()?).ok()?,
        },
        "enterprise.restorePerson" => AdminChange::Restore {
            person: PersonId::new(given.person.take()?).ok()?,
        },
        _ => return None,
    };
    let EnterprisePrepareAdminPayload {
        organization_name: None,
        expires_at_ms: None,
        invite: None,
        organization: None,
        policy: None,
        identity: None,
        admins: None,
        person: None,
        display_name: None,
    } = given
    else {
        return None;
    };
    Some(change)
}
