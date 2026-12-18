use super::socket::{failure, failure_with_details, success};
use super::state::ProductRouteState;
use crate::enterprise::application::{
    status_of, Asked, EnterpriseStatus, Left, LinkedOrganization, OwnTeamsRefused, Passed,
    MAX_STATUS_ORGANIZATIONS,
};
use crate::enterprise::publication::rule_of;
use nessa_auth::application::org_publication::{LeaveRequest, RuleChangeError, RuleChangeRequest};
use nessa_auth::application::session::{AuthenticatedSession, ReadCurrentSession};
use nessa_auth::domain::{DirectoryListing, MembershipRole, OrganizationId, OrganizationRule};
use nessa_enterprise::domain::{
    directory_page, directory_teams as listed_teams, DirectoryCursor, DirectoryQuery, DirectoryRow,
    EnterpriseView, OrgPolicy, OrgState, Refusal,
};
use nessa_protocol::product::generated::{
    DirectoryErrorCode, DirectoryOrganization, DirectoryPerson, DirectorySearchParams,
    DirectorySearchResult, DirectoryTeam, DirectoryTeamsParams, DirectoryTeamsResult,
    EnterpriseErrorCode, EnterpriseLeaveErrorCode, EnterpriseLeaveResult, EnterpriseOrganization,
    EnterpriseRole, EnterpriseStatusResult, EnterpriseViewAge, OrgDirectoryListing,
    OrgPolicyErrorCode, OrgPolicyGetResult, OrgPolicySetParams, OrgPolicySetResult, OrgRule,
};
use nessa_protocol::protocol::{OutgoingMessage, RequestFrame, MAX_PAYLOAD_BYTES};
use serde_json::json;
use std::sync::Arc;

pub(super) async fn status(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    frame: RequestFrame,
) -> OutgoingMessage {
    let Some(linked) = state.accounts.enterprise.clone() else {
        return failure(
            &frame.id,
            EnterpriseErrorCode::EnterpriseNotConfigured.as_str(),
        );
    };
    let link = &linked.link;
    let snapshot = match (ReadCurrentSession {
        access: state.access.as_ref(),
        clock: state.clock.as_ref(),
    })
    .execute(session)
    .await
    {
        Ok(snapshot) => snapshot,
        Err(error) if error.is_momentary() => {
            return failure(&frame.id, "temporarily_unavailable");
        }
        Err(_) => return failure(&frame.id, "forbidden"),
    };
    let organization_admin = snapshot.membership.role() == MembershipRole::Admin;
    match status_of(link, organization_admin, state.clock.unix_milliseconds()) {
        Some(status) => success(&frame.id, &result(&frame.id, status)),
        None => failure(
            &frame.id,
            EnterpriseErrorCode::EnterpriseUnavailable.as_str(),
        ),
    }
}

fn result(request_id: &str, status: EnterpriseStatus) -> EnterpriseStatusResult {
    let offered = status.organizations.len();
    let rows: Vec<EnterpriseOrganization> = status
        .organizations
        .into_iter()
        .take(MAX_STATUS_ORGANIZATIONS)
        .map(|row| EnterpriseOrganization {
            organization_id: row.organization.as_str().to_owned(),
            name: row.name,
            state: match row.state {
                OrgState::Joined => "joined",
                OrgState::Leaving => "leaving",
                OrgState::Left => "left",
            }
            .to_owned(),
            yours: row.yours,
        })
        .collect();
    let mut answer = EnterpriseStatusResult {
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
    let limit = MAX_PAYLOAD_BYTES as usize;
    let mut size = success(request_id, &answer)
        .to_wire_text()
        .map_or(usize::MAX, |wire| wire.len());
    for row in rows {
        let row_len = serde_json::to_string(&row).map_or(usize::MAX, |text| {
            text.len() + usize::from(!answer.organizations.is_empty())
        });
        if size.saturating_add(row_len) > limit {
            break;
        }
        size = size.saturating_add(row_len);
        answer.organizations.push(row);
    }
    answer.complete = answer.organizations.len() == offered;
    answer
}

pub(super) async fn leave(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    frame: RequestFrame,
) -> OutgoingMessage {
    let Some(linked) = state.accounts.enterprise.clone() else {
        return failure(
            &frame.id,
            EnterpriseErrorCode::EnterpriseNotConfigured.as_str(),
        );
    };
    let request = LeaveRequest {
        organization: session.context().organization_id().clone(),
        initiator: session.context().principal_id().clone(),
        at: state.clock.unix_seconds(),
    };
    match linked.leave(request).await {
        Asked::Left(outcome) => left(&frame.id, outcome),
        Asked::NotMember => failure(&frame.id, "forbidden"),
        Asked::NotRecorded => failure(
            &frame.id,
            EnterpriseErrorCode::EnterpriseUnavailable.as_str(),
        ),
    }
}

fn left(request_id: &str, outcome: Left) -> OutgoingMessage {
    match outcome {
        Left::Leaving => success(
            request_id,
            &EnterpriseLeaveResult {
                state: "leaving".to_owned(),
            },
        ),
        Left::NotPublished(Passed::TooLarge) => failure(
            request_id,
            EnterpriseLeaveErrorCode::EnterprisePublicationTooLarge.as_str(),
        ),
        Left::Refused(Refusal::EnterpriseOfOne) => failure(
            request_id,
            EnterpriseLeaveErrorCode::EnterpriseOfOne.as_str(),
        ),
        Left::Refused(refusal) => failure_with_details(
            request_id,
            EnterpriseLeaveErrorCode::EnterpriseRefused.as_str(),
            json!({ "refusal": refusal.as_str() }),
        ),
        Left::NotPublished(_) | Left::Busy | Left::Unreachable | Left::RegistryUnavailable => {
            failure(
                request_id,
                EnterpriseErrorCode::EnterpriseUnavailable.as_str(),
            )
        }
    }
}

fn wire_rule(rule: OrganizationRule) -> OrgRule {
    OrgRule {
        directory: match rule.directory {
            DirectoryListing::Listed => OrgDirectoryListing::Listed,
            DirectoryListing::Hidden => OrgDirectoryListing::Hidden,
        },
        sharing_out: rule.sharing_out,
        sharing_in: rule.sharing_in,
    }
}

fn stored_rule(rule: &OrgRule) -> OrganizationRule {
    OrganizationRule {
        directory: match rule.directory {
            OrgDirectoryListing::Listed => DirectoryListing::Listed,
            OrgDirectoryListing::Hidden => DirectoryListing::Hidden,
        },
        sharing_out: rule.sharing_out,
        sharing_in: rule.sharing_in,
    }
}

pub(super) async fn rule(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    frame: RequestFrame,
) -> OutgoingMessage {
    let Some(rules) = state.accounts.org_rules.clone() else {
        return failure(&frame.id, OrgPolicyErrorCode::OrgPolicyUnavailable.as_str());
    };
    let enterprise_policy = state
        .accounts
        .enterprise
        .as_ref()
        .and_then(|linked| linked.link.cache().held())
        .map_or(OrgPolicy::OPEN, |view| view.policy());
    match rules.snapshot(session.context().organization_id()).await {
        Ok(snapshot) => success(
            &frame.id,
            &OrgPolicyGetResult {
                revision: snapshot.revision,
                rule: wire_rule(snapshot.rule.unwrap_or_else(|| rule_of(enterprise_policy))),
                chosen: snapshot.rule.is_some(),
            },
        ),
        Err(_) => failure(&frame.id, OrgPolicyErrorCode::OrgPolicyUnavailable.as_str()),
    }
}

pub(super) async fn set_rule(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    frame: RequestFrame,
) -> OutgoingMessage {
    let Some(rules) = state.accounts.org_rules.clone() else {
        return failure(&frame.id, OrgPolicyErrorCode::OrgPolicyUnavailable.as_str());
    };
    let Ok(params) = serde_json::from_value::<OrgPolicySetParams>(frame.params) else {
        return failure(&frame.id, "invalid_request");
    };
    let request = RuleChangeRequest {
        organization: session.context().organization_id().clone(),
        initiator: session.context().principal_id().clone(),
        base_revision: params.revision,
        rule: params.rule.as_ref().map(stored_rule),
        at: state.clock.unix_seconds(),
    };
    match rules.set_rule(request).await {
        Ok(revision) => success(&frame.id, &OrgPolicySetResult { revision }),
        Err(RuleChangeError::RevisionConflict { revision }) => failure_with_details(
            &frame.id,
            "revision_conflict",
            json!({ "revision": revision }),
        ),
        Err(RuleChangeError::NotMember) => failure(&frame.id, "forbidden"),
        Err(RuleChangeError::Capacity) => {
            failure(&frame.id, OrgPolicyErrorCode::OrgPolicyCapacity.as_str())
        }
        Err(RuleChangeError::Unavailable) => {
            failure(&frame.id, OrgPolicyErrorCode::OrgPolicyUnavailable.as_str())
        }
    }
}

#[cfg(test)]
#[path = "enterprise_tests.rs"]
mod tests;

const DIRECTORY_PAGE_BYTES: usize = 49_152;

fn directory_failure(request_id: &str, code: DirectoryErrorCode) -> OutgoingMessage {
    failure(request_id, code.as_str())
}

fn held_view(
    state: &ProductRouteState,
    request_id: &str,
) -> Result<(Arc<LinkedOrganization>, EnterpriseView), OutgoingMessage> {
    let Some(linked) = state.accounts.enterprise.clone() else {
        return Err(directory_failure(
            request_id,
            DirectoryErrorCode::EnterpriseNotConfigured,
        ));
    };
    let Some(view) = linked.link.cache().held() else {
        return Err(directory_failure(
            request_id,
            DirectoryErrorCode::EnterpriseUnavailable,
        ));
    };
    Ok((linked, view))
}

fn wire_size<T: serde::Serialize>(request_id: &str, answer: &T) -> usize {
    success(request_id, answer)
        .to_wire_text()
        .map_or(usize::MAX, |wire| wire.len())
}

fn added_size<T: serde::Serialize>(row: &T, first: bool) -> usize {
    serde_json::to_string(row).map_or(usize::MAX, |text| text.len() + usize::from(!first))
}

fn directory_person(row: &DirectoryRow<'_>) -> DirectoryPerson {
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

pub(super) async fn directory_search(
    state: &ProductRouteState,
    frame: RequestFrame,
) -> OutgoingMessage {
    let Ok(params) = serde_json::from_value::<DirectorySearchParams>(frame.params) else {
        return directory_failure(&frame.id, DirectoryErrorCode::InvalidRequest);
    };
    let Ok(query) = DirectoryQuery::new(&params.query) else {
        return directory_failure(&frame.id, DirectoryErrorCode::InvalidRequest);
    };
    let after = match params.after.as_deref().map(DirectoryCursor::parse) {
        None => None,
        Some(Ok(cursor)) => Some(cursor),
        Some(Err(_)) => return directory_failure(&frame.id, DirectoryErrorCode::InvalidRequest),
    };
    let view = match held_view(state, &frame.id) {
        Ok((_, view)) => view,
        Err(refused) => return refused,
    };
    let Ok(page) = directory_page(
        &view,
        &query,
        after.as_ref(),
        state.clock.unix_milliseconds(),
    ) else {
        return directory_failure(&frame.id, DirectoryErrorCode::DirectoryViewTooOld);
    };
    let mut answer = DirectorySearchResult {
        people: Vec::new(),
        after: None,
    };
    let mut size = wire_size(&frame.id, &answer);
    let mut last = None;
    let mut cut = false;
    for row in &page.people {
        let person = directory_person(row);
        let row_size = added_size(&person, answer.people.is_empty())
            .saturating_add(row.key.encode().len() + 2);
        if size.saturating_add(row_size) > DIRECTORY_PAGE_BYTES {
            cut = true;
            break;
        }
        size = size.saturating_add(row_size);
        answer.people.push(person);
        last = Some(&row.key);
    }
    answer.after = if cut {
        last.map(DirectoryCursor::encode)
    } else {
        page.after.as_ref().map(DirectoryCursor::encode)
    };
    success(&frame.id, &answer)
}

pub(super) async fn directory_teams(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    frame: RequestFrame,
) -> OutgoingMessage {
    let Ok(params) = serde_json::from_value::<DirectoryTeamsParams>(frame.params) else {
        return directory_failure(&frame.id, DirectoryErrorCode::InvalidRequest);
    };
    let Ok(organization) = OrganizationId::new(params.organization) else {
        return directory_failure(&frame.id, DirectoryErrorCode::InvalidRequest);
    };
    let (linked, view) = match held_view(state, &frame.id) {
        Ok(found) => found,
        Err(refused) => return refused,
    };
    let mut teams: Vec<DirectoryTeam> = if organization == *session.context().organization_id() {
        match linked.link.own_teams(linked.registry.as_ref()).await {
            Ok(own) => own
                .into_iter()
                .map(|team| DirectoryTeam {
                    group: team.group.as_str().to_owned(),
                    name: team.name.as_str().to_owned(),
                    members: team
                        .members
                        .iter()
                        .map(|person| person.as_str().to_owned())
                        .collect(),
                })
                .collect(),
            Err(OwnTeamsRefused::NoView | OwnTeamsRefused::RegistryUnavailable) => {
                return directory_failure(&frame.id, DirectoryErrorCode::EnterpriseUnavailable)
            }
        }
    } else {
        let Ok(listed) = listed_teams(&view, &organization, state.clock.unix_milliseconds()) else {
            return directory_failure(&frame.id, DirectoryErrorCode::DirectoryViewTooOld);
        };
        listed
            .iter()
            .map(|found| DirectoryTeam {
                group: found.team.group.as_str().to_owned(),
                name: found.team.name.as_str().to_owned(),
                members: found
                    .members
                    .into_iter()
                    .flatten()
                    .map(|person| person.as_str().to_owned())
                    .collect(),
            })
            .collect()
    };
    teams.sort_by(|a, b| (&a.name, &a.group).cmp(&(&b.name, &b.group)));
    let offered = teams.len();
    let mut answer = DirectoryTeamsResult {
        teams: Vec::new(),
        complete: false,
    };
    let mut size = wire_size(&frame.id, &answer);
    for team in teams {
        let team_size = added_size(&team, answer.teams.is_empty());
        if size.saturating_add(team_size) > DIRECTORY_PAGE_BYTES {
            break;
        }
        size = size.saturating_add(team_size);
        answer.teams.push(team);
    }
    answer.complete = answer.teams.len() == offered;
    success(&frame.id, &answer)
}
