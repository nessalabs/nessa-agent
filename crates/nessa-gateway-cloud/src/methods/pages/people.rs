use nessa_auth_ports::application::session::AuthenticatedSession;
use nessa_builders::application::{Caller as BuildersCaller, PersonHere, PersonState};
use nessa_cloud_contract::InviteRole;
use nessa_contract_cloud::shapes::{
    PageInviteRole, PagePerson, PagePersonResult, PagePersonState, PagesInviteParams,
    PagesListPeopleParams, PagesListPeopleResult, PagesRemovePersonParams, PagesRemovePersonResult,
    PagesSetRoleParams,
};
use nessa_gateway_frame::Caller;

use super::asked::{cursor, email_fits, ids_fit, known, request};
use super::refusals::not_built;
use super::shown::{cut, to_wire_role};
use super::PagesArea;
use crate::methods::refusal::Refusal;

const MOST_PERSON_NAME_BYTES: usize = 320;

pub(super) fn builder(session: &AuthenticatedSession) -> BuildersCaller {
    let context = session.context();
    BuildersCaller {
        organization_id: context.organization_id().as_str().to_owned(),
        principal_id: context.principal_id().as_str().to_owned(),
        credential_id: context.credential_id().as_str().to_owned(),
    }
}

fn cloud_role(role: PageInviteRole) -> InviteRole {
    match role {
        PageInviteRole::Build => InviteRole::Build,
        PageInviteRole::Edit => InviteRole::Edit,
        PageInviteRole::Comment => InviteRole::Comment,
        PageInviteRole::View => InviteRole::View,
    }
}

fn shown(person: PersonHere) -> PagePerson {
    let member = person.member;
    let name = if member.name.is_empty() {
        member.email.clone().unwrap_or_else(|| "?".into())
    } else {
        member.name
    };
    PagePerson {
        person_id: member.member,
        name: cut(&name, MOST_PERSON_NAME_BYTES).to_owned(),
        email: member.email,
        role: to_wire_role(member.role),
        state: match person.state {
            PersonState::Joined => PagePersonState::Joined,
            PersonState::Invited => PagePersonState::Invited,
            PersonState::WaitingForKey => PagePersonState::WaitingForKey,
        },
        here: member.here,
        check_code: person.check_code,
        revision: member.revision,
    }
}

pub(super) async fn people(
    area: &PagesArea,
    _: &Caller,
    asked: PagesListPeopleParams,
) -> Result<PagesListPeopleResult, Refusal> {
    let building = area.building()?;
    ids_fit(&[&asked.page_id])?;
    let after = cursor(&asked.after)?;
    let builders = building.for_one_sign_in().await.builders;
    let listed = builders.people(&asked.page_id, after).await;
    let listed = listed.map_err(not_built)?;
    Ok(PagesListPeopleResult {
        items: listed.people.into_iter().map(shown).collect(),
        next: listed.next,
    })
}

pub(super) async fn invite(
    area: &PagesArea,
    caller: &Caller,
    asked: PagesInviteParams,
) -> Result<PagePersonResult, Refusal> {
    let building = area.building()?;
    let request_id = request(asked.request_id)?;
    ids_fit(&[&asked.page_id])?;
    known(email_fits(&asked.email))?;
    let builders = building.for_one_sign_in().await.builders;
    let by = builder(caller.session());
    let person = builders.invite(
        &by,
        &request_id,
        &asked.page_id,
        &asked.email,
        cloud_role(asked.role),
    );
    let person = shown(person.await.map_err(not_built)?);
    Ok(PagePersonResult { request_id, person })
}

pub(super) async fn set_role(
    area: &PagesArea,
    caller: &Caller,
    asked: PagesSetRoleParams,
) -> Result<PagePersonResult, Refusal> {
    let building = area.building()?;
    let request_id = request(asked.request_id)?;
    ids_fit(&[&asked.page_id, &asked.person_id])?;
    let builders = building.for_one_sign_in().await.builders;
    let by = builder(caller.session());
    let person = builders.set_role(
        &by,
        &request_id,
        &asked.page_id,
        &asked.person_id,
        asked.if_person_revision,
        cloud_role(asked.role),
    );
    let person = shown(person.await.map_err(not_built)?);
    Ok(PagePersonResult { request_id, person })
}

pub(super) async fn remove_person(
    area: &PagesArea,
    caller: &Caller,
    asked: PagesRemovePersonParams,
) -> Result<PagesRemovePersonResult, Refusal> {
    let building = area.building()?;
    let request_id = request(asked.request_id)?;
    ids_fit(&[&asked.page_id, &asked.person_id])?;
    let builders = building.for_one_sign_in().await.builders;
    let by = builder(caller.session());
    let removed = builders.remove_person(
        &by,
        &request_id,
        &asked.page_id,
        &asked.person_id,
        asked.if_person_revision,
    );
    removed.await.map_err(not_built)?;
    Ok(PagesRemovePersonResult {
        request_id,
        person_id: asked.person_id,
    })
}
