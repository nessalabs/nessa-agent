use nessa_auth::application::session::AuthenticatedSession;
use nessa_builders::application::{PersonHere, PersonState};
use nessa_cloud_contract::{InviteRole, PageRole as CloudPageRole};
use nessa_protocol::product::generated::{
    PageErrorCode, PageInviteParams, PageInviteRole, PagePeopleParams, PagePeopleResult,
    PagePerson, PagePersonResult, PagePersonState, PageRemovePersonParams, PageRemovePersonResult,
    PageRole, PageSetRoleParams,
};
use nessa_protocol::protocol::{OutgoingMessage, RequestFrame};

use super::not_available::refuse;
use super::page_builds::{asked, caller, cursor_fits, cut, ids_fit, refusal_of, request_fits};
use super::socket::{failure, success};
use super::state::ProductRouteState;

const MOST_PERSON_NAME_BYTES: usize = 320;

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
        role: match member.role {
            CloudPageRole::Owner => PageRole::Owner,
            CloudPageRole::Build => PageRole::Build,
            CloudPageRole::Edit => PageRole::Edit,
            CloudPageRole::Comment => PageRole::Comment,
            CloudPageRole::View => PageRole::View,
        },
        state: match person.state {
            PersonState::Joined => PagePersonState::Joined,
            PersonState::Invited => PagePersonState::Invited,
            PersonState::WaitingForKey => PagePersonState::WaitingForKey,
        },
        here: member.here,
        check_code: person.check_code,
        change: member.revision,
    }
}

pub(super) async fn dispatch(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    frame: RequestFrame,
) -> OutgoingMessage {
    let Some(building) = state.accounts.page_builders.clone() else {
        return refuse(
            frame,
            PageErrorCode::InvalidRequest.as_str(),
            PageErrorCode::NotAvailableYet.as_str(),
        );
    };
    let id = frame.id.clone();
    let caller = caller(session);
    let builders = building.for_one_sign_in().await.builders;
    let answered = match frame.method.as_str() {
        "page.people" => {
            asked::<PagePeopleParams>(frame.params, async |params| {
                ids_fit(&[&params.page_id])?;
                cursor_fits(params.cursor.as_deref())?;
                let listed = builders
                    .people(&params.page_id, params.cursor.as_deref())
                    .await
                    .map_err(refusal_of)?;
                Ok(success(
                    &id,
                    &PagePeopleResult {
                        people: listed.people.into_iter().map(shown).collect(),
                        next: listed.next,
                    },
                ))
            })
            .await
        }
        "page.invite" => {
            asked::<PageInviteParams>(frame.params, async |params| {
                request_fits(&params.request_id)?;
                ids_fit(&[&params.page_id])?;
                if !email_fits(&params.email) {
                    return Err(PageErrorCode::InvalidRequest.into());
                }
                let person = builders
                    .invite(
                        &caller,
                        &params.request_id,
                        &params.page_id,
                        &params.email,
                        cloud_role(params.role),
                    )
                    .await
                    .map_err(refusal_of)?;
                Ok(person_answer(&id, params.request_id, person))
            })
            .await
        }
        "page.setRole" => {
            asked::<PageSetRoleParams>(frame.params, async |params| {
                request_fits(&params.request_id)?;
                ids_fit(&[&params.page_id, &params.person_id])?;
                let person = builders
                    .set_role(
                        &caller,
                        &params.request_id,
                        &params.page_id,
                        &params.person_id,
                        params.expected_person_change,
                        cloud_role(params.role),
                    )
                    .await
                    .map_err(refusal_of)?;
                Ok(person_answer(&id, params.request_id, person))
            })
            .await
        }
        "page.removePerson" => {
            asked::<PageRemovePersonParams>(frame.params, async |params| {
                request_fits(&params.request_id)?;
                ids_fit(&[&params.page_id, &params.person_id])?;
                builders
                    .remove_person(
                        &caller,
                        &params.request_id,
                        &params.page_id,
                        &params.person_id,
                        params.expected_person_change,
                    )
                    .await
                    .map_err(refusal_of)?;
                Ok(success(
                    &id,
                    &PageRemovePersonResult {
                        request_id: params.request_id,
                        person_id: params.person_id,
                    },
                ))
            })
            .await
        }
        _ => return failure(&id, "unknown_method"),
    };
    answered.unwrap_or_else(|refusal| refusal.answer(&id))
}

fn person_answer(id: &str, request_id: String, person: PersonHere) -> OutgoingMessage {
    success(
        id,
        &PagePersonResult {
            request_id,
            person: shown(person),
        },
    )
}

fn email_fits(email: &str) -> bool {
    let plain = |part: &str, most: usize| {
        (1..=most).contains(&part.chars().count())
            && !part
                .chars()
                .any(|one| one.is_whitespace() || one.is_control() || one == '@')
    };
    email.len() <= 320
        && email
            .split_once('@')
            .is_some_and(|(name, host)| plain(name, 64) && plain(host, 255))
}
