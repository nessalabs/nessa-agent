use async_trait::async_trait;
use nessa_contract_people::methods::{
    EnterpriseGet, EnterpriseGetError, EnterpriseListAdmins, EnterpriseListAdminsError,
    EnterpriseListInvites, EnterpriseListInvitesError, EnterpriseListPeople,
    EnterpriseListPeopleError,
};
use nessa_contract_people::shapes::{
    DirectoryOrganization, EnterpriseAdminRow, EnterpriseGetResult, EnterpriseInviteIssuer,
    EnterpriseListAdminsResult, EnterpriseListInvitesResult, EnterpriseListPeopleParams,
    EnterpriseListPeopleResult, EnterpriseOpenInvite, EnterpriseOrganization, EnterprisePeopleOrg,
    EnterprisePeoplePerson, EnterpriseRole, EnterpriseViewAge,
};
use nessa_enterprise::application::{
    AdminPeopleAnswer, AdminPerson, MAX_ADMIN_PEOPLE_PAGE, MAX_ADMIN_PEOPLE_QUERY_BYTES,
};
use nessa_enterprise::domain::{
    directory_admins, DirectoryAdmin, OrgState, PersonId, Standing, MAX_ENTERPRISE_ADMINS,
};
use nessa_enterprise::link::application::{
    EnterpriseStatus as Status, OpenInvite, StatusRow, MAX_OPEN_INVITES, MAX_STATUS_ORGANIZATIONS,
};
use nessa_gateway_frame::{fit, Caller, Handle, Refused};
use nessa_product_values::{NoParams, SharedRefusal};
use nessa_protocol::protocol::LISTED_ROOM_BYTES;

use super::refusals::RefusedByEnterprise;
use super::{view_of, well_formed, EnterpriseArea};

const CURSOR_ROOM: usize = 256;

#[async_trait]
impl Handle<EnterpriseGet> for EnterpriseArea {
    async fn handle(
        &self,
        caller: &Caller,
        _: NoParams,
    ) -> Result<EnterpriseGetResult, Refused<EnterpriseGetError>> {
        let linked = self.linked()?;
        let here = self.current_role(caller).await? == nessa_auth::domain::MembershipRole::Admin;
        let now = self.clock.unix_milliseconds();
        let status = linked.status(caller.principal(), here, now).await;
        let status = status.ok_or(Refused::Shared(SharedRefusal::Unavailable))?;
        Ok(told(status, LISTED_ROOM_BYTES))
    }
}

pub(super) fn told(status: Status, room: usize) -> EnterpriseGetResult {
    let mut answer = EnterpriseGetResult {
        enterprise_id: status.enterprise.as_str().to_owned(),
        name: status.name,
        of_one: status.of_one,
        role: status.admin.map(|admin| {
            if admin {
                EnterpriseRole::Admin
            } else {
                EnterpriseRole::Member
            }
        }),
        organizations: Vec::new(),
        complete: false,
        view: EnterpriseViewAge {
            revision: status.revision,
            issued_at_ms: status.issued_at_ms,
            age_ms: status.age_ms,
            max_age_ms: status.max_age_ms,
            fresh: status.fresh,
        },
    };
    let rest = serde_json::to_vec(&answer).map_or(usize::MAX, |bytes| bytes.len());
    let rows = status.organizations.into_iter().map(organization).collect();
    let room = room.saturating_sub(rest);
    (answer.organizations, answer.complete) = fit(rows, MAX_STATUS_ORGANIZATIONS, room);
    answer
}

fn organization(row: StatusRow) -> EnterpriseOrganization {
    EnterpriseOrganization {
        organization_id: row.organization.as_str().to_owned(),
        name: row.name,
        state: match row.state {
            OrgState::Joined => "joined",
            OrgState::Leaving => "leaving",
            OrgState::Left => "left",
        }
        .to_owned(),
        yours: row.yours,
    }
}

#[async_trait]
impl Handle<EnterpriseListInvites> for EnterpriseArea {
    async fn handle(
        &self,
        caller: &Caller,
        _: NoParams,
    ) -> Result<EnterpriseListInvitesResult, Refused<EnterpriseListInvitesError>> {
        let linked = self.linked()?;
        let view = view_of(linked)?;
        let may_list = if view.of_one() {
            self.may_list_local_invites(caller, view.of_one()).await?
        } else {
            linked.may_list_invites(caller.principal()).await
        };
        if !may_list {
            return Err(Refused::Shared(SharedRefusal::NotAllowed));
        }
        let open = linked
            .invites()
            .ok_or(Refused::Shared(SharedRefusal::Unavailable))?;
        let open = open.into_iter().map(open_invite).collect();
        let (items, complete) = fit(open, MAX_OPEN_INVITES, LISTED_ROOM_BYTES);
        Ok(EnterpriseListInvitesResult { items, complete })
    }
}

#[async_trait]
impl Handle<EnterpriseListAdmins> for EnterpriseArea {
    async fn handle(
        &self,
        _: &Caller,
        _: NoParams,
    ) -> Result<EnterpriseListAdminsResult, Refused<EnterpriseListAdminsError>> {
        let view = view_of(self.linked()?)?;
        let admins = directory_admins(&view).into_iter().map(admin).collect();
        let (items, complete) = fit(admins, MAX_ENTERPRISE_ADMINS, LISTED_ROOM_BYTES);
        Ok(EnterpriseListAdminsResult { items, complete })
    }
}

fn admin(found: DirectoryAdmin<'_>) -> EnterpriseAdminRow {
    EnterpriseAdminRow {
        person: found.person.as_str().to_owned(),
        name: found
            .known
            .map(|person| person.display_name().as_str().to_owned()),
        organization: found.organization.map(|entry| DirectoryOrganization {
            organization: entry.organization.as_str().to_owned(),
            name: entry.name.as_str().to_owned(),
        }),
    }
}

fn open_invite(open: OpenInvite) -> EnterpriseOpenInvite {
    EnterpriseOpenInvite {
        invite: open.invite.as_str().to_owned(),
        organization_name: open.organization_name,
        issued_by: open.issued_by.map(|(person, name)| EnterpriseInviteIssuer {
            person: person.as_str().to_owned(),
            name,
        }),
        expires_at_ms: open.expires_at_ms,
    }
}

#[async_trait]
impl Handle<EnterpriseListPeople> for EnterpriseArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: EnterpriseListPeopleParams,
    ) -> Result<EnterpriseListPeopleResult, Refused<EnterpriseListPeopleError>> {
        let query = params.query.as_deref();
        well_formed(
            query
                .is_none_or(|query| query.len() <= MAX_ADMIN_PEOPLE_QUERY_BYTES)
                .then_some(()),
        )?;
        let after = params
            .after
            .map(|after| well_formed(PersonId::new(after).ok()));
        let after = after.transpose()?;
        let standing = params.standing.map(|named| well_formed(standing(&named)));
        let standing = standing.transpose()?;
        let linked = self.linked()?;
        let found = linked
            .admin_people(caller.principal(), query, after.as_ref(), standing)
            .await;
        let page = match found {
            AdminPeopleAnswer::Page(page) => page,
            AdminPeopleAnswer::Refused(refusal) => {
                return Err(Refused::Because(EnterpriseListPeopleError::because(
                    refusal,
                )))
            }
            AdminPeopleAnswer::Unavailable => {
                return Err(Refused::Shared(SharedRefusal::Unavailable))
            }
        };
        let rows = page.people.into_iter().map(person).collect();
        let room = LISTED_ROOM_BYTES - CURSOR_ROOM;
        let (items, whole) = fit(rows, MAX_ADMIN_PEOPLE_PAGE, room);
        if !whole && items.is_empty() {
            return Err(Refused::Shared(SharedRefusal::TooLarge));
        }
        let next = if whole {
            page.after.map(|id| id.as_str().to_owned())
        } else {
            items.last().map(|last| last.person.clone())
        };
        Ok(EnterpriseListPeopleResult { items, next })
    }
}

fn standing(named: &str) -> Option<Standing> {
    let all = [Standing::Active, Standing::Suspended, Standing::Removed];
    all.into_iter().find(|standing| standing.as_str() == named)
}

fn person(found: AdminPerson) -> EnterprisePeoplePerson {
    EnterprisePeoplePerson {
        person: found.person.as_str().to_owned(),
        name: found.name.as_str().to_owned(),
        email: found.email.map(|email| email.as_str().to_owned()),
        standing: found.standing.as_str().to_owned(),
        organizations: found
            .organizations
            .into_iter()
            .map(|org| EnterprisePeopleOrg {
                organization: org.organization.as_str().to_owned(),
                name: org.name.as_str().to_owned(),
            })
            .collect(),
    }
}
