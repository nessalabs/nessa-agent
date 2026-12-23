use async_trait::async_trait;
use nessa_auth::application::hosted_people::{InviteId, InviteRequest};
use nessa_auth::application::people_admin::PersonRenameRequest;
use nessa_auth::domain::{NormalizedEmail, PersonName, PrincipalId};
use nessa_gateway_frame::{Caller, Handle, Refused};
use nessa_product_values::SharedRefusal;
use nessa_protocol::product::generated::{
    PersonChangeResult, PersonInviteParams, PersonInviteResult, PersonRemoveParams,
    PersonRenameParams, PersonRenameResult, PersonRestoreParams, PersonSetRoleParams,
    PersonWithdrawInviteParams,
};
use nessa_protocol::product::methods::{
    PersonInvite, PersonInviteError, PersonRemove, PersonRemoveError, PersonRename,
    PersonRenameError, PersonRestore, PersonRestoreError, PersonSetRole, PersonSetRoleError,
    PersonWithdrawInvite, PersonWithdrawInviteError,
};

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
impl Handle<PersonRename> for PeopleArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: PersonRenameParams,
    ) -> Result<PersonRenameResult, Refused<PersonRenameError>> {
        let request = PersonRenameRequest {
            organization: caller.organization().clone(),
            initiator: caller.principal().clone(),
            base_revision: params.revision,
            person: person(params.principal_id)?,
            name: name(params.display_name)?,
            at: self.clock.unix_seconds(),
        };
        let revision = self.names.rename(request).await.map_err(not_renamed)?;
        Ok(PersonRenameResult { revision })
    }
}

#[async_trait]
impl Handle<PersonInvite> for PeopleArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: PersonInviteParams,
    ) -> Result<PersonInviteResult, Refused<PersonInviteError>> {
        let request = InviteRequest {
            email: well_formed(NormalizedEmail::parse(&params.email).ok())?,
            role: external_role(params.role),
            display_name: params.display_name.map(name).transpose()?,
        };
        let (people, act) = self.roster(caller)?;
        let invite = people.invite(request, &act).await;
        Ok(PersonInviteResult {
            invite_id: invite.map_err(FromRoster::refused)?.as_str().to_owned(),
        })
    }
}

#[async_trait]
impl Handle<PersonWithdrawInvite> for PeopleArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: PersonWithdrawInviteParams,
    ) -> Result<PersonChangeResult, Refused<PersonWithdrawInviteError>> {
        let invite = well_formed(InviteId::parse(&params.invite_id))?;
        let (people, act) = self.roster(caller)?;
        let withdrawn = people.withdraw(&invite, &act).await;
        withdrawn.map_err(FromRoster::refused)?;
        Ok(PersonChangeResult {})
    }
}

#[async_trait]
impl Handle<PersonRemove> for PeopleArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: PersonRemoveParams,
    ) -> Result<PersonChangeResult, Refused<PersonRemoveError>> {
        let person = person(params.principal_id)?;
        let (people, act) = self.roster(caller)?;
        let removed = people.remove(&person, &act).await;
        removed.map_err(FromRoster::refused)?;
        Ok(PersonChangeResult {})
    }
}

#[async_trait]
impl Handle<PersonRestore> for PeopleArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: PersonRestoreParams,
    ) -> Result<PersonChangeResult, Refused<PersonRestoreError>> {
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
impl Handle<PersonSetRole> for PeopleArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: PersonSetRoleParams,
    ) -> Result<PersonChangeResult, Refused<PersonSetRoleError>> {
        let person = person(params.principal_id)?;
        let (people, act) = self.roster(caller)?;
        let given = people
            .set_role(&person, external_role(params.role), &act)
            .await;
        given.map_err(FromRoster::refused)?;
        Ok(PersonChangeResult {})
    }
}
