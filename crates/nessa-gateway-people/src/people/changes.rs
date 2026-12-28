use async_trait::async_trait;
use nessa_auth::application::people_admin::PersonRenameRequest;
use nessa_auth::{application::hosted_people::InviteId, application::hosted_people::InviteRequest};
use nessa_auth::{domain::NormalizedEmail, domain::PersonName, domain::PrincipalId};
use nessa_contract_people::methods::{
    InvitesCreate, InvitesCreateError, InvitesRevoke, InvitesRevokeError, PeopleRemove,
    PeopleRemoveError, PeopleRename, PeopleRenameError, PeopleRestore, PeopleRestoreError,
    PeopleSetRole, PeopleSetRoleError,
};
use nessa_contract_people::shapes::{
    InvitesCreateParams, InvitesCreateResult, InvitesRevokeParams, PeopleRemoveParams,
    PeopleRenameParams, PeopleRenameResult, PeopleRestoreParams, PeopleSetRoleParams,
    PersonChangeResult,
};
use nessa_gateway_frame::{Caller, Handle, Refused};
use nessa_product_values::SharedRefusal;

use super::refusals::{not_renamed, FromRoster};
use super::{external_role, PeopleArea};

fn well_formed<T, E>(value: Option<T>) -> Result<T, Refused<E>> {
    value.ok_or(Refused::Shared(SharedRefusal::InvalidRequest))
}

fn person<E>(id: String) -> Result<PrincipalId, Refused<E>> {
    well_formed(PrincipalId::new(id).ok())
}

fn name<E>(name: String) -> Result<PersonName, Refused<E>> {
    well_formed(PersonName::new(name).ok())
}

#[async_trait]
impl Handle<PeopleRename> for PeopleArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: PeopleRenameParams,
    ) -> Result<PeopleRenameResult, Refused<PeopleRenameError>> {
        let request = PersonRenameRequest {
            organization: caller.organization().clone(),
            initiator: caller.principal().clone(),
            base_revision: params.if_revision,
            person: person(params.principal_id)?,
            name: name(params.display_name)?,
            at: self.clock.unix_seconds(),
        };
        let revision = self.names.rename(request).await.map_err(not_renamed)?;
        Ok(PeopleRenameResult { revision })
    }
}

#[async_trait]
impl Handle<InvitesCreate> for PeopleArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: InvitesCreateParams,
    ) -> Result<InvitesCreateResult, Refused<InvitesCreateError>> {
        let request = InviteRequest {
            email: well_formed(NormalizedEmail::parse(&params.email).ok())?,
            role: external_role(params.role),
            display_name: params.display_name.map(name).transpose()?,
        };
        let (people, act) = self.roster(caller)?;
        let invite = people.invite(request, &act).await;
        Ok(InvitesCreateResult {
            invite_id: invite.map_err(FromRoster::refused)?.as_str().to_owned(),
        })
    }
}

#[async_trait]
impl Handle<InvitesRevoke> for PeopleArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: InvitesRevokeParams,
    ) -> Result<PersonChangeResult, Refused<InvitesRevokeError>> {
        let invite = well_formed(InviteId::parse(&params.invite_id))?;
        let (people, act) = self.roster(caller)?;
        let withdrawn = people.withdraw(&invite, &act).await;
        withdrawn.map_err(FromRoster::refused)?;
        Ok(PersonChangeResult {})
    }
}

#[async_trait]
impl Handle<PeopleRemove> for PeopleArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: PeopleRemoveParams,
    ) -> Result<PersonChangeResult, Refused<PeopleRemoveError>> {
        let person = person(params.principal_id)?;
        let (people, act) = self.roster(caller)?;
        let removed = people.remove(&person, &act).await;
        removed.map_err(FromRoster::refused)?;
        Ok(PersonChangeResult {})
    }
}

#[async_trait]
impl Handle<PeopleRestore> for PeopleArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: PeopleRestoreParams,
    ) -> Result<PersonChangeResult, Refused<PeopleRestoreError>> {
        let person = person(params.principal_id)?;
        let (people, act) = self.roster(caller)?;
        let restored = people
            .restore(&person, external_role(params.role), &act)
            .await;
        restored.map_err(FromRoster::refused)?;
        Ok(PersonChangeResult {})
    }
}

#[async_trait]
impl Handle<PeopleSetRole> for PeopleArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: PeopleSetRoleParams,
    ) -> Result<PersonChangeResult, Refused<PeopleSetRoleError>> {
        let person = person(params.principal_id)?;
        let (people, act) = self.roster(caller)?;
        let given = people
            .set_role(&person, external_role(params.role), &act)
            .await;
        given.map_err(FromRoster::refused)?;
        Ok(PersonChangeResult {})
    }
}
