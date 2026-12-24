use async_trait::async_trait;
use nessa_auth::domain::OrganizationId;
use nessa_contract_people::methods::{
    EnterpriseListTeams, EnterpriseListTeamsError, EnterpriseSearchPeople,
    EnterpriseSearchPeopleError,
};
use nessa_contract_people::shapes::{
    DirectoryOrganization, DirectoryPerson, DirectoryTeam, EnterpriseListTeamsParams,
    EnterpriseListTeamsResult, EnterpriseSearchPeopleParams, EnterpriseSearchPeopleResult,
};
use nessa_enterprise::domain::{
    directory_page, directory_teams, DirectoryCursor, DirectoryQuery, DirectoryRefused,
    DirectoryRow, PersonId, DIRECTORY_PAGE, MAX_CURSOR_BYTES, MAX_PUBLISHED_TEAMS,
};
use nessa_enterprise::link::application::{LinkedOrganization, OwnTeamsRefused};
use nessa_gateway_frame::{fit, Caller, Handle, Refused};
use nessa_product_values::SharedRefusal;
use nessa_protocol::protocol::LISTED_ROOM_BYTES;

use super::{view_of, well_formed, EnterpriseArea};

const CURSOR_ROOM: usize = MAX_CURSOR_BYTES + 32;

#[async_trait]
impl Handle<EnterpriseSearchPeople> for EnterpriseArea {
    async fn handle(
        &self,
        _: &Caller,
        params: EnterpriseSearchPeopleParams,
    ) -> Result<EnterpriseSearchPeopleResult, Refused<EnterpriseSearchPeopleError>> {
        let query = well_formed(DirectoryQuery::new(&params.query).ok())?;
        let after = params.after.as_deref();
        let after = after.map(|after| well_formed(DirectoryCursor::parse(after).ok()));
        let after = after.transpose()?;
        let view = view_of(self.linked()?)?;
        let now = self.clock.unix_milliseconds();
        let page = directory_page(&view, &query, after.as_ref(), now).map_err(|refused| {
            Refused::Because(match refused {
                DirectoryRefused::ViewTooOld => EnterpriseSearchPeopleError::DirectoryViewTooOld,
                DirectoryRefused::CursorStale => EnterpriseSearchPeopleError::PageExpired,
            })
        })?;
        let rows: Vec<_> = page.people.iter().map(person).collect();
        let (items, whole) = fit(rows, DIRECTORY_PAGE, LISTED_ROOM_BYTES - CURSOR_ROOM);
        let next = if whole {
            page.after.as_ref().map(DirectoryCursor::encode)
        } else {
            let last = items.len().checked_sub(1);
            let last = last.and_then(|last| page.people.get(last));
            last.map(|row| row.key.encode())
        };
        Ok(EnterpriseSearchPeopleResult { items, next })
    }
}

fn person(row: &DirectoryRow<'_>) -> DirectoryPerson {
    DirectoryPerson {
        person: row.person.id().as_str().to_owned(),
        name: row.person.display_name().as_str().to_owned(),
        email: row.person.email().map(|email| email.as_str().to_owned()),
        standing: row.person.standing().as_str().to_owned(),
        organizations: row
            .organizations
            .iter()
            .map(|entry| DirectoryOrganization {
                organization: entry.organization.as_str().to_owned(),
                name: entry.name.as_str().to_owned(),
            })
            .collect(),
    }
}

#[async_trait]
impl Handle<EnterpriseListTeams> for EnterpriseArea {
    async fn handle(
        &self,
        _: &Caller,
        params: EnterpriseListTeamsParams,
    ) -> Result<EnterpriseListTeamsResult, Refused<EnterpriseListTeamsError>> {
        let organization = well_formed(OrganizationId::new(params.organization).ok())?;
        let linked = self.linked()?;
        let mut teams = if organization == *linked.link.organization() {
            self.own_teams(linked).await?
        } else {
            self.teams_of(linked, &organization)?
        };
        teams.sort_by(|a, b| (&a.name, &a.group).cmp(&(&b.name, &b.group)));
        let (items, complete) = fit(teams, MAX_PUBLISHED_TEAMS, LISTED_ROOM_BYTES);
        Ok(EnterpriseListTeamsResult { items, complete })
    }
}

impl EnterpriseArea {
    async fn own_teams(
        &self,
        linked: &LinkedOrganization,
    ) -> Result<Vec<DirectoryTeam>, Refused<EnterpriseListTeamsError>> {
        let registry = linked.registry.as_ref();
        let own = linked.link.own_teams(registry, self.clock.as_ref()).await;
        let own = own.map_err(|refused| {
            Refused::Because(match refused {
                OwnTeamsRefused::ViewTooOld => EnterpriseListTeamsError::DirectoryViewTooOld,
                OwnTeamsRefused::NoView | OwnTeamsRefused::RegistryUnavailable => {
                    return Refused::Shared(SharedRefusal::Unavailable)
                }
            })
        })?;
        Ok(own
            .into_iter()
            .map(|team| DirectoryTeam {
                group: team.group.as_str().to_owned(),
                name: team.name.as_str().to_owned(),
                members: Some(ids(&team.members)),
            })
            .collect())
    }

    fn teams_of(
        &self,
        linked: &LinkedOrganization,
        organization: &OrganizationId,
    ) -> Result<Vec<DirectoryTeam>, Refused<EnterpriseListTeamsError>> {
        let view = view_of(linked)?;
        let listed = directory_teams(&view, organization, self.clock.unix_milliseconds());
        let listed =
            listed.map_err(|_| Refused::Because(EnterpriseListTeamsError::DirectoryViewTooOld))?;
        Ok(listed
            .iter()
            .map(|found| DirectoryTeam {
                group: found.team.group.as_str().to_owned(),
                name: found.team.name.as_str().to_owned(),
                members: found.members.map(ids),
            })
            .collect())
    }
}

fn ids<'a>(members: impl IntoIterator<Item = &'a PersonId>) -> Vec<String> {
    members
        .into_iter()
        .map(|person| person.as_str().to_owned())
        .collect()
}
