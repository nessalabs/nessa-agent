use async_trait::async_trait;
use nessa_auth::{domain::OrganizationId, domain::PersonName};
use nessa_contract_people::methods::{
    EnterpriseCreateInvite, EnterpriseCreateInviteError, EnterpriseRemoveOrganization,
    EnterpriseRemoveOrganizationError, EnterpriseRemovePerson, EnterpriseRemovePersonError,
    EnterpriseRenamePerson, EnterpriseRenamePersonError, EnterpriseRestorePerson,
    EnterpriseRestorePersonError, EnterpriseRevokeInvite, EnterpriseRevokeInviteError,
    EnterpriseSetAdmins, EnterpriseSetAdminsError, EnterpriseSetIdentity,
    EnterpriseSetIdentityError, EnterpriseSetPolicy, EnterpriseSetPolicyError,
    EnterpriseSuspendPerson, EnterpriseSuspendPersonError,
};
use nessa_contract_people::shapes::{
    EnterpriseCreateInviteParams, EnterpriseCreateInviteResult, EnterprisePersonStandingParams,
    EnterpriseRemoveOrganizationParams, EnterpriseRenamePersonParams, EnterpriseRevisionResult,
    EnterpriseRevokeInviteParams, EnterpriseSetAdminsParams, EnterpriseSetIdentityParams,
    EnterpriseSetPolicyParams,
};
use nessa_enterprise::application::{AdminCaller, AdminChange, AdminRelayAnswer};
use nessa_enterprise::domain::{InviteRef, Milliseconds, OrgName, PersonId, Refusal, Revision};
use nessa_enterprise::link::application::LinkedOrganization;
use nessa_gateway_frame::{Caller, Handle, Refused};
use nessa_product_values::SharedRefusal;

use super::prepared::{admin_set, identity_source, policy};
use super::refusals::OfAdmin;
use super::{view_of, well_formed, EnterpriseArea};

struct Asked {
    expected_revision: u64,
    id_token: Option<String>,
    change: Option<AdminChange>,
}

impl EnterpriseArea {
    async fn relay<E: OfAdmin>(
        &self,
        caller: &Caller,
        asked: Asked,
    ) -> Result<AdminRelayAnswer, Refused<E>> {
        let change = well_formed(asked.change)?;
        let expected = well_formed(Revision::new(asked.expected_revision).ok())?;
        let linked = self.linked()?;
        let by = who_asks(linked, caller, asked.id_token.as_deref()).await?;
        match linked.relay_admin(expected, by, change).await {
            AdminRelayAnswer::Refused(refusal) => Err(Refused::Because(E::because(refusal))),
            AdminRelayAnswer::SessionInvalid => Err(Refused::Because(E::SIGN_IN_REQUIRED)),
            AdminRelayAnswer::Conflict => {
                let now = linked.moved_from(expected).await;
                let revision = now
                    .ok_or(Refused::Shared(SharedRefusal::Unavailable))?
                    .get();
                Err(Refused::Shared(SharedRefusal::RevisionMoved {
                    revision: Some(revision),
                }))
            }
            AdminRelayAnswer::Unavailable => {
                Err(Refused::UnknownShared(SharedRefusal::Unavailable))
            }
            done @ (AdminRelayAnswer::Committed(_) | AdminRelayAnswer::Invited { .. }) => Ok(done),
        }
    }

    async fn change<E: OfAdmin>(
        &self,
        caller: &Caller,
        asked: Asked,
    ) -> Result<EnterpriseRevisionResult, Refused<E>> {
        match self.relay(caller, asked).await? {
            AdminRelayAnswer::Committed(revision) => Ok(EnterpriseRevisionResult {
                revision: revision.get(),
            }),
            _ => Err(Refused::UnknownShared(SharedRefusal::Unavailable)),
        }
    }
}

async fn who_asks<'a, E: OfAdmin>(
    linked: &LinkedOrganization,
    caller: &Caller,
    id_token: Option<&'a str>,
) -> Result<AdminCaller<'a>, Refused<E>> {
    if !view_of(linked)?.of_one() {
        let token = id_token.ok_or(Refused::Because(E::SIGN_IN_REQUIRED))?;
        return Ok(AdminCaller::Token(token));
    }
    let person = linked.local_person(caller.principal()).await;
    let person = person.ok_or(Refused::Because(E::because(Refusal::NotPermitted)))?;
    Ok(AdminCaller::Local(person))
}

#[async_trait]
impl Handle<EnterpriseCreateInvite> for EnterpriseArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: EnterpriseCreateInviteParams,
    ) -> Result<EnterpriseCreateInviteResult, Refused<EnterpriseCreateInviteError>> {
        let name = OrgName::new(params.organization_name).ok();
        let until = Milliseconds::new(params.expires_at_ms).ok();
        let asked = Asked {
            expected_revision: params.if_revision,
            id_token: params.id_token,
            change: name
                .zip(until)
                .map(|(organization_name, expires_at_ms)| AdminChange::Invite {
                    organization_name,
                    expires_at_ms,
                }),
        };
        let lost = Refused::UnknownShared(SharedRefusal::Unavailable);
        let AdminRelayAnswer::Invited {
            revision,
            invite,
            token,
        } = self.relay(caller, asked).await?
        else {
            return Err(lost);
        };
        Ok(EnterpriseCreateInviteResult {
            revision: revision.get(),
            invite: invite.as_str().to_owned(),
            fingerprint: token.fingerprint().as_str().to_owned(),
            expires_at_ms: token.expires_at_ms.get(),
            token: self.linked()?.encode_invite_token(&token).ok_or(lost)?,
        })
    }
}

#[async_trait]
impl Handle<EnterpriseRevokeInvite> for EnterpriseArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: EnterpriseRevokeInviteParams,
    ) -> Result<EnterpriseRevisionResult, Refused<EnterpriseRevokeInviteError>> {
        let invite = InviteRef::parse(&params.invite).ok();
        let asked = Asked {
            expected_revision: params.if_revision,
            id_token: params.id_token,
            change: invite.map(|invite| AdminChange::WithdrawInvite { invite }),
        };
        self.change(caller, asked).await
    }
}

#[async_trait]
impl Handle<EnterpriseRemoveOrganization> for EnterpriseArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: EnterpriseRemoveOrganizationParams,
    ) -> Result<EnterpriseRevisionResult, Refused<EnterpriseRemoveOrganizationError>> {
        let organization = OrganizationId::new(params.organization).ok();
        let asked = Asked {
            expected_revision: params.if_revision,
            id_token: params.id_token,
            change: organization.map(|organization| AdminChange::RemoveOrg { organization }),
        };
        self.change(caller, asked).await
    }
}

#[async_trait]
impl Handle<EnterpriseSetPolicy> for EnterpriseArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: EnterpriseSetPolicyParams,
    ) -> Result<EnterpriseRevisionResult, Refused<EnterpriseSetPolicyError>> {
        let policy = policy(&params.policy);
        let asked = Asked {
            expected_revision: params.if_revision,
            id_token: params.id_token,
            change: Some(AdminChange::SetPolicy { policy }),
        };
        self.change(caller, asked).await
    }
}

#[async_trait]
impl Handle<EnterpriseSetIdentity> for EnterpriseArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: EnterpriseSetIdentityParams,
    ) -> Result<EnterpriseRevisionResult, Refused<EnterpriseSetIdentityError>> {
        let identity = identity_source(params.identity);
        let asked = Asked {
            expected_revision: params.if_revision,
            id_token: params.id_token,
            change: identity.map(|identity| AdminChange::SetIdentity { identity }),
        };
        self.change(caller, asked).await
    }
}

#[async_trait]
impl Handle<EnterpriseSetAdmins> for EnterpriseArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: EnterpriseSetAdminsParams,
    ) -> Result<EnterpriseRevisionResult, Refused<EnterpriseSetAdminsError>> {
        let admins = admin_set(params.admins);
        let asked = Asked {
            expected_revision: params.if_revision,
            id_token: params.id_token,
            change: admins.map(|admins| AdminChange::SetAdmins { admins }),
        };
        self.change(caller, asked).await
    }
}

#[async_trait]
impl Handle<EnterpriseRenamePerson> for EnterpriseArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: EnterpriseRenamePersonParams,
    ) -> Result<EnterpriseRevisionResult, Refused<EnterpriseRenamePersonError>> {
        let person = PersonId::new(params.person).ok();
        let name = PersonName::new(params.display_name).ok();
        let asked = Asked {
            expected_revision: params.if_revision,
            id_token: params.id_token,
            change: person
                .zip(name)
                .map(|(person, display_name)| AdminChange::Rename {
                    person,
                    display_name,
                }),
        };
        self.change(caller, asked).await
    }
}

fn standing(params: EnterprisePersonStandingParams, change: fn(PersonId) -> AdminChange) -> Asked {
    Asked {
        expected_revision: params.if_revision,
        id_token: params.id_token,
        change: PersonId::new(params.person).ok().map(change),
    }
}

#[async_trait]
impl Handle<EnterpriseSuspendPerson> for EnterpriseArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: EnterprisePersonStandingParams,
    ) -> Result<EnterpriseRevisionResult, Refused<EnterpriseSuspendPersonError>> {
        let asked = standing(params, |person| AdminChange::Suspend { person });
        self.change(caller, asked).await
    }
}

#[async_trait]
impl Handle<EnterpriseRemovePerson> for EnterpriseArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: EnterprisePersonStandingParams,
    ) -> Result<EnterpriseRevisionResult, Refused<EnterpriseRemovePersonError>> {
        let asked = standing(params, |person| AdminChange::Remove { person });
        self.change(caller, asked).await
    }
}

#[async_trait]
impl Handle<EnterpriseRestorePerson> for EnterpriseArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: EnterprisePersonStandingParams,
    ) -> Result<EnterpriseRevisionResult, Refused<EnterpriseRestorePersonError>> {
        let asked = standing(params, |person| AdminChange::Restore { person });
        self.change(caller, asked).await
    }
}
