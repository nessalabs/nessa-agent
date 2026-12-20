use super::owners::{within_frame, FRAME_ROOM};
use super::socket::{failure, failure_with_details, success};
use super::state::ProductRouteState;
use crate::enterprise::application::{
    status_of, Asked, EnterpriseStatus, InspectInviteError, JoinOutcome, Left, LinkedOrganization,
    OwnTeamsRefused, Passed, RepinOutcome, MAX_OPEN_INVITES, MAX_STATUS_ORGANIZATIONS,
};
use crate::enterprise::publication::{policy_of, rule_of};
use nessa_auth::application::org_publication::{LeaveRequest, RuleChangeError, RuleChangeRequest};
use nessa_auth::application::session::{AuthenticatedSession, ReadCurrentSession};
use nessa_auth::domain::{DirectoryListing, MembershipRole, OrganizationId, OrganizationRule};
use nessa_enterprise::application::{
    AdminCaller, AdminChange, AdminPeopleAnswer, AdminRelayAnswer,
};
use nessa_enterprise::domain::{
    directory_page, directory_teams as listed_teams, ClientId, DirectoryCursor, DirectoryQuery,
    DirectoryRefused, DirectoryRow, IdentitySource, InviteRef, Issuer, MembershipSource,
    Milliseconds, OrgName, OrgPolicy, OrgState, PersonId, Refusal, Revision, Standing,
    DIRECTORY_PAGE, MAX_PUBLISHED_TEAMS,
};
use nessa_protocol::product::generated::{
    DirectoryErrorCode, DirectoryOrganization, DirectoryPerson, DirectorySearchParams,
    DirectorySearchResult, DirectoryTeam, DirectoryTeamsParams, DirectoryTeamsResult,
    EnterpriseAdminErrorCode, EnterpriseAdminsSetParams, EnterpriseErrorCode,
    EnterpriseIdentitySource, EnterpriseInspectInviteResult, EnterpriseInviteIssuer,
    EnterpriseInviteParams, EnterpriseInviteResult, EnterpriseInvitesResult,
    EnterpriseJoinErrorCode, EnterpriseJoinResult, EnterpriseLeaveErrorCode, EnterpriseLeaveResult,
    EnterpriseMembershipSource, EnterpriseOpenInvite, EnterpriseOrganization, EnterprisePeopleOrg,
    EnterprisePeopleParams, EnterprisePeoplePerson, EnterprisePeopleResult,
    EnterprisePersonRenameParams, EnterprisePersonStandingParams, EnterprisePrepareAdminParams,
    EnterprisePrepareAdminPayload, EnterprisePrepareAdminResult, EnterpriseRemoveOrgParams,
    EnterpriseRevisionResult, EnterpriseRole, EnterpriseSetIdentityParams,
    EnterpriseSetPolicyParams, EnterpriseStatusResult, EnterpriseTokenParams, EnterpriseViewAge,
    EnterpriseWithdrawInviteParams, OrgDirectoryListing, OrgPolicyErrorCode, OrgPolicyGetResult,
    OrgPolicySetParams, OrgPolicySetResult, OrgRule,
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
        Ok(revision) => {
            if let Some(visitor) = state.accounts.visitor.as_ref() {
                visitor.roster.wake_sweep();
            }
            success(&frame.id, &OrgPolicySetResult { revision })
        }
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

const CURSOR_ROOM: usize = nessa_enterprise::domain::MAX_CURSOR_BYTES + 32;

fn directory_failure(request_id: &str, code: DirectoryErrorCode) -> OutgoingMessage {
    failure(request_id, code.as_str())
}

async fn directory_link(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    request_id: &str,
) -> Result<Arc<LinkedOrganization>, Box<OutgoingMessage>> {
    match super::read_access::paired_binding(state, session).await {
        Ok(None) => {}
        Ok(Some(_)) => return Err(Box::new(failure(request_id, "forbidden"))),
        Err(code) => return Err(Box::new(failure(request_id, code))),
    }
    state.accounts.enterprise.clone().ok_or_else(|| {
        Box::new(directory_failure(
            request_id,
            DirectoryErrorCode::EnterpriseNotConfigured,
        ))
    })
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

fn person_ids<'a>(members: impl IntoIterator<Item = &'a PersonId>) -> Vec<String> {
    members
        .into_iter()
        .map(|person| person.as_str().to_owned())
        .collect()
}

pub(super) async fn directory_search(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    frame: RequestFrame,
) -> OutgoingMessage {
    let linked = match directory_link(state, session, &frame.id).await {
        Ok(linked) => linked,
        Err(refused) => return *refused,
    };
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
    let Some(view) = linked.link.cache().held() else {
        return directory_failure(&frame.id, DirectoryErrorCode::EnterpriseUnavailable);
    };
    let page = match directory_page(
        &view,
        &query,
        after.as_ref(),
        state.clock.unix_milliseconds(),
    ) {
        Ok(page) => page,
        Err(DirectoryRefused::ViewTooOld) => {
            return directory_failure(&frame.id, DirectoryErrorCode::DirectoryViewTooOld)
        }
        Err(DirectoryRefused::CursorStale) => {
            return directory_failure(&frame.id, DirectoryErrorCode::DirectoryCursorStale)
        }
    };
    let rows: Vec<DirectoryPerson> = page.people.iter().map(directory_person).collect();
    let (people, whole) = within_frame(rows, DIRECTORY_PAGE, FRAME_ROOM - CURSOR_ROOM);
    let after = if whole {
        page.after.as_ref().map(DirectoryCursor::encode)
    } else {
        people
            .len()
            .checked_sub(1)
            .and_then(|last| page.people.get(last))
            .map(|row| row.key.encode())
    };
    success(&frame.id, &DirectorySearchResult { people, after })
}

pub(super) async fn directory_teams(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    frame: RequestFrame,
) -> OutgoingMessage {
    let linked = match directory_link(state, session, &frame.id).await {
        Ok(linked) => linked,
        Err(refused) => return *refused,
    };
    let Ok(params) = serde_json::from_value::<DirectoryTeamsParams>(frame.params) else {
        return directory_failure(&frame.id, DirectoryErrorCode::InvalidRequest);
    };
    let Ok(organization) = OrganizationId::new(params.organization) else {
        return directory_failure(&frame.id, DirectoryErrorCode::InvalidRequest);
    };
    let mut teams: Vec<DirectoryTeam> = if organization == *linked.link.organization() {
        match linked
            .link
            .own_teams(linked.registry.as_ref(), state.clock.as_ref())
            .await
        {
            Ok(own) => own
                .into_iter()
                .map(|team| DirectoryTeam {
                    group: team.group.as_str().to_owned(),
                    name: team.name.as_str().to_owned(),
                    members: Some(person_ids(&team.members)),
                })
                .collect(),
            Err(OwnTeamsRefused::ViewTooOld) => {
                return directory_failure(&frame.id, DirectoryErrorCode::DirectoryViewTooOld)
            }
            Err(OwnTeamsRefused::NoView | OwnTeamsRefused::RegistryUnavailable) => {
                return directory_failure(&frame.id, DirectoryErrorCode::EnterpriseUnavailable)
            }
        }
    } else {
        let Some(view) = linked.link.cache().held() else {
            return directory_failure(&frame.id, DirectoryErrorCode::EnterpriseUnavailable);
        };
        let Ok(listed) = listed_teams(&view, &organization, state.clock.unix_milliseconds()) else {
            return directory_failure(&frame.id, DirectoryErrorCode::DirectoryViewTooOld);
        };
        listed
            .iter()
            .map(|found| DirectoryTeam {
                group: found.team.group.as_str().to_owned(),
                name: found.team.name.as_str().to_owned(),
                members: found.members.map(person_ids),
            })
            .collect()
    };
    teams.sort_by(|a, b| (&a.name, &a.group).cmp(&(&b.name, &b.group)));
    let (teams, complete) = within_frame(teams, MAX_PUBLISHED_TEAMS, FRAME_ROOM);
    success(&frame.id, &DirectoryTeamsResult { teams, complete })
}

fn domain_policy(rule: &OrgRule) -> OrgPolicy {
    policy_of(stored_rule(rule))
}

fn domain_identity(identity: &EnterpriseIdentitySource) -> Option<IdentitySource> {
    Some(IdentitySource {
        issuer: Issuer::new(identity.issuer.clone()).ok()?,
        client: ClientId::new(identity.client.clone()).ok()?,
        membership: match identity.membership {
            EnterpriseMembershipSource::TokenClaim => MembershipSource::TokenClaim,
            EnterpriseMembershipSource::Roster => MembershipSource::Roster,
            EnterpriseMembershipSource::Feed => MembershipSource::Feed,
            EnterpriseMembershipSource::Listing => MembershipSource::Listing,
        },
    })
}

fn domain_admins(admins: Vec<String>) -> Option<nessa_enterprise::domain::AdminSet> {
    let people = admins
        .into_iter()
        .map(PersonId::new)
        .collect::<Result<std::collections::BTreeSet<_>, _>>()
        .ok()?;
    nessa_enterprise::domain::AdminSet::new(people).ok()
}

fn prepare_change(method: &str, payload: EnterprisePrepareAdminPayload) -> Option<AdminChange> {
    match (method, payload) {
        (
            "enterprise.invite",
            EnterprisePrepareAdminPayload {
                organization_name: Some(name),
                expires_at_ms: Some(expires_at_ms),
                invite: None,
                organization: None,
                policy: None,
                identity: None,
                admins: None,
                person: None,
                display_name: None,
            },
        ) => Some(AdminChange::Invite {
            organization_name: OrgName::new(name).ok()?,
            expires_at_ms: Milliseconds::new(expires_at_ms).ok()?,
        }),
        (
            "enterprise.withdrawInvite",
            EnterprisePrepareAdminPayload {
                organization_name: None,
                expires_at_ms: None,
                invite: Some(invite),
                organization: None,
                policy: None,
                identity: None,
                admins: None,
                person: None,
                display_name: None,
            },
        ) => Some(AdminChange::WithdrawInvite {
            invite: InviteRef::parse(&invite).ok()?,
        }),
        (
            "enterprise.removeOrg",
            EnterprisePrepareAdminPayload {
                organization_name: None,
                expires_at_ms: None,
                invite: None,
                organization: Some(organization),
                policy: None,
                identity: None,
                admins: None,
                person: None,
                display_name: None,
            },
        ) => Some(AdminChange::RemoveOrg {
            organization: OrganizationId::new(organization).ok()?,
        }),
        (
            "enterprise.setPolicy",
            EnterprisePrepareAdminPayload {
                organization_name: None,
                expires_at_ms: None,
                invite: None,
                organization: None,
                policy: Some(policy),
                identity: None,
                admins: None,
                person: None,
                display_name: None,
            },
        ) => Some(AdminChange::SetPolicy {
            policy: domain_policy(&policy),
        }),
        (
            "enterprise.setIdentity",
            EnterprisePrepareAdminPayload {
                organization_name: None,
                expires_at_ms: None,
                invite: None,
                organization: None,
                policy: None,
                identity: Some(identity),
                admins: None,
                person: None,
                display_name: None,
            },
        ) => Some(AdminChange::SetIdentity {
            identity: domain_identity(&identity)?,
        }),
        (
            "enterprise.admins.set",
            EnterprisePrepareAdminPayload {
                organization_name: None,
                expires_at_ms: None,
                invite: None,
                organization: None,
                policy: None,
                identity: None,
                admins: Some(admins),
                person: None,
                display_name: None,
            },
        ) => Some(AdminChange::SetAdmins {
            admins: domain_admins(admins)?,
        }),
        (
            "enterprise.person.rename",
            EnterprisePrepareAdminPayload {
                organization_name: None,
                expires_at_ms: None,
                invite: None,
                organization: None,
                policy: None,
                identity: None,
                admins: None,
                person: Some(person),
                display_name: Some(display_name),
            },
        ) => Some(AdminChange::Rename {
            person: PersonId::new(person).ok()?,
            display_name: nessa_auth::domain::PersonName::new(display_name).ok()?,
        }),
        (
            "enterprise.person.suspend",
            EnterprisePrepareAdminPayload {
                organization_name: None,
                expires_at_ms: None,
                invite: None,
                organization: None,
                policy: None,
                identity: None,
                admins: None,
                person: Some(person),
                display_name: None,
            },
        ) => Some(AdminChange::Suspend {
            person: PersonId::new(person).ok()?,
        }),
        (
            "enterprise.person.remove",
            EnterprisePrepareAdminPayload {
                organization_name: None,
                expires_at_ms: None,
                invite: None,
                organization: None,
                policy: None,
                identity: None,
                admins: None,
                person: Some(person),
                display_name: None,
            },
        ) => Some(AdminChange::Remove {
            person: PersonId::new(person).ok()?,
        }),
        (
            "enterprise.person.restore",
            EnterprisePrepareAdminPayload {
                organization_name: None,
                expires_at_ms: None,
                invite: None,
                organization: None,
                policy: None,
                identity: None,
                admins: None,
                person: Some(person),
                display_name: None,
            },
        ) => Some(AdminChange::Restore {
            person: PersonId::new(person).ok()?,
        }),
        _ => None,
    }
}

pub(super) async fn inspect_invite(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    frame: RequestFrame,
) -> OutgoingMessage {
    let linked = match directory_link(state, session, &frame.id).await {
        Ok(linked) => linked,
        Err(refused) => return *refused,
    };
    let Ok(params) = serde_json::from_value::<EnterpriseTokenParams>(frame.params) else {
        return failure(&frame.id, "invalid_request");
    };
    match linked.inspect_invite(&params.token) {
        Ok(inspected) => success(
            &frame.id,
            &EnterpriseInspectInviteResult {
                enterprise: inspected.enterprise.as_str().to_owned(),
                enterprise_name: inspected.enterprise_name,
                organization_name: inspected.organization_name,
                expires_at_ms: inspected.expires_at_ms,
                authority_origin: inspected.authority_origin,
                fingerprint: inspected.fingerprint,
            },
        ),
        Err(InspectInviteError::InvalidToken) => failure(
            &frame.id,
            EnterpriseJoinErrorCode::InviteTokenInvalid.as_str(),
        ),
        Err(InspectInviteError::Unavailable) => failure(
            &frame.id,
            EnterpriseErrorCode::EnterpriseUnavailable.as_str(),
        ),
    }
}

pub(super) async fn join(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    frame: RequestFrame,
) -> OutgoingMessage {
    let linked = match directory_link(state, session, &frame.id).await {
        Ok(linked) => linked,
        Err(refused) => return *refused,
    };
    let Ok(params) = serde_json::from_value::<EnterpriseTokenParams>(frame.params) else {
        return failure(&frame.id, "invalid_request");
    };
    match linked.join(&params.token).await {
        JoinOutcome::Joined {
            enterprise,
            revision,
        } => success(
            &frame.id,
            &EnterpriseJoinResult {
                state: "joined".to_owned(),
                enterprise: enterprise.as_str().to_owned(),
                revision: revision.get(),
            },
        ),
        JoinOutcome::InviteTokenInvalid => failure(
            &frame.id,
            EnterpriseJoinErrorCode::InviteTokenInvalid.as_str(),
        ),
        JoinOutcome::Refused(refusal) => failure_with_details(
            &frame.id,
            EnterpriseJoinErrorCode::EnterpriseRefused.as_str(),
            json!({ "refusal": refusal.as_str() }),
        ),
        JoinOutcome::Unavailable => failure(
            &frame.id,
            EnterpriseErrorCode::EnterpriseUnavailable.as_str(),
        ),
    }
}

pub(super) async fn repin(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    frame: RequestFrame,
) -> OutgoingMessage {
    let linked = match directory_link(state, session, &frame.id).await {
        Ok(linked) => linked,
        Err(refused) => return *refused,
    };
    let Ok(params) = serde_json::from_value::<EnterpriseTokenParams>(frame.params) else {
        return failure(&frame.id, "invalid_request");
    };
    match linked.repin(&params.token).await {
        RepinOutcome::Repinned { revision } => success(
            &frame.id,
            &EnterpriseRevisionResult {
                revision: revision.get(),
            },
        ),
        RepinOutcome::InviteTokenInvalid => failure(
            &frame.id,
            EnterpriseJoinErrorCode::InviteTokenInvalid.as_str(),
        ),
        RepinOutcome::Unavailable => failure(
            &frame.id,
            EnterpriseErrorCode::EnterpriseUnavailable.as_str(),
        ),
    }
}

pub(super) async fn invites(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    frame: RequestFrame,
) -> OutgoingMessage {
    let linked = match directory_link(state, session, &frame.id).await {
        Ok(linked) => linked,
        Err(refused) => return *refused,
    };
    let Some(view) = linked.link.cache().held() else {
        return failure(
            &frame.id,
            EnterpriseErrorCode::EnterpriseUnavailable.as_str(),
        );
    };
    if !view.of_one() {
        let Some(person) = linked.local_person(session.context().principal_id()).await else {
            return failure(&frame.id, "forbidden");
        };
        let Some(policy) = &linked.policy else {
            return failure(&frame.id, "forbidden");
        };
        if !policy.may_list_invites(&person, &view) {
            return failure(&frame.id, "forbidden");
        }
    } else {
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
        if snapshot.membership.role() != MembershipRole::Admin {
            return failure(&frame.id, "forbidden");
        }
    }
    let Some(rows) = linked.invites() else {
        return failure(
            &frame.id,
            EnterpriseErrorCode::EnterpriseUnavailable.as_str(),
        );
    };
    let rows: Vec<EnterpriseOpenInvite> = rows
        .into_iter()
        .map(|row| EnterpriseOpenInvite {
            invite: row.invite.as_str().to_owned(),
            organization_name: row.organization_name,
            issued_by: row.issued_by.map(|(person, name)| EnterpriseInviteIssuer {
                person: person.as_str().to_owned(),
                name,
            }),
            expires_at_ms: row.expires_at_ms,
        })
        .collect();
    let (invites, complete) = within_frame(rows, MAX_OPEN_INVITES, FRAME_ROOM);
    success(&frame.id, &EnterpriseInvitesResult { invites, complete })
}

pub(super) async fn prepare_admin(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    frame: RequestFrame,
) -> OutgoingMessage {
    let linked = match directory_link(state, session, &frame.id).await {
        Ok(linked) => linked,
        Err(refused) => return *refused,
    };
    let Ok(params) = serde_json::from_value::<EnterprisePrepareAdminParams>(frame.params) else {
        return failure(&frame.id, "invalid_request");
    };
    let Some(change) = prepare_change(params.method.as_str(), params.params) else {
        return failure(&frame.id, "invalid_request");
    };
    let Some(prepared) = linked.prepare_admin(&change) else {
        return failure(
            &frame.id,
            EnterpriseErrorCode::EnterpriseUnavailable.as_str(),
        );
    };
    success(
        &frame.id,
        &EnterprisePrepareAdminResult {
            expected_revision: prepared.expected_revision.get(),
            nonce: prepared.nonce,
            issuer: prepared.issuer,
            client_id: prepared.client_id,
        },
    )
}

async fn resolve_admin_caller<'a>(
    session: &AuthenticatedSession,
    linked: &LinkedOrganization,
    request_id: &str,
    id_token: Option<&'a str>,
) -> Result<AdminCaller<'a>, Box<OutgoingMessage>> {
    let Some(view) = linked.link.cache().held() else {
        return Err(Box::new(failure(
            request_id,
            EnterpriseErrorCode::EnterpriseUnavailable.as_str(),
        )));
    };
    if !view.of_one() {
        return id_token.map(AdminCaller::Token).ok_or_else(|| {
            Box::new(failure(
                request_id,
                EnterpriseAdminErrorCode::EnterpriseSignInRequired.as_str(),
            ))
        });
    }
    let person = linked
        .local_person(session.context().principal_id())
        .await
        .ok_or_else(|| {
            Box::new(failure_with_details(
                request_id,
                EnterpriseAdminErrorCode::EnterpriseRefused.as_str(),
                json!({ "refusal": Refusal::NotPermitted.as_str() }),
            ))
        })?;
    Ok(AdminCaller::Local(person))
}

fn admin_failure(request_id: &str, answer: AdminRelayAnswer) -> OutgoingMessage {
    match answer {
        AdminRelayAnswer::Refused(refusal) => failure_with_details(
            request_id,
            EnterpriseAdminErrorCode::EnterpriseRefused.as_str(),
            json!({ "refusal": refusal.as_str() }),
        ),
        AdminRelayAnswer::SessionInvalid => failure(
            request_id,
            EnterpriseAdminErrorCode::EnterpriseSignInRequired.as_str(),
        ),
        AdminRelayAnswer::Conflict => failure(
            request_id,
            EnterpriseAdminErrorCode::RevisionConflict.as_str(),
        ),
        AdminRelayAnswer::Unavailable
        | AdminRelayAnswer::Committed(_)
        | AdminRelayAnswer::Invited { .. } => failure(
            request_id,
            EnterpriseErrorCode::EnterpriseUnavailable.as_str(),
        ),
    }
}

async fn relay_revision(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    request_id: &str,
    expected_revision: u64,
    id_token: Option<&str>,
    change: AdminChange,
) -> OutgoingMessage {
    let linked = match directory_link(state, session, request_id).await {
        Ok(linked) => linked,
        Err(refused) => return *refused,
    };
    let Ok(expected) = Revision::new(expected_revision) else {
        return failure(request_id, "invalid_request");
    };
    let caller = match resolve_admin_caller(session, &linked, request_id, id_token).await {
        Ok(caller) => caller,
        Err(refused) => return *refused,
    };
    match linked.relay_admin(expected, caller, change).await {
        AdminRelayAnswer::Committed(revision) => success(
            request_id,
            &EnterpriseRevisionResult {
                revision: revision.get(),
            },
        ),
        other => admin_failure(request_id, other),
    }
}

pub(super) async fn invite(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    frame: RequestFrame,
) -> OutgoingMessage {
    let linked = match directory_link(state, session, &frame.id).await {
        Ok(linked) => linked,
        Err(refused) => return *refused,
    };
    let Ok(params) = serde_json::from_value::<EnterpriseInviteParams>(frame.params) else {
        return failure(&frame.id, "invalid_request");
    };
    let (Ok(expected), Ok(organization_name), Ok(expires_at_ms)) = (
        Revision::new(params.expected_revision),
        OrgName::new(params.organization_name),
        Milliseconds::new(params.expires_at_ms),
    ) else {
        return failure(&frame.id, "invalid_request");
    };
    let caller =
        match resolve_admin_caller(session, &linked, &frame.id, params.id_token.as_deref()).await {
            Ok(caller) => caller,
            Err(refused) => return *refused,
        };
    let change = AdminChange::Invite {
        organization_name,
        expires_at_ms,
    };
    match linked.relay_admin(expected, caller, change).await {
        AdminRelayAnswer::Invited {
            revision,
            invite,
            token,
        } => {
            let Some(encoded) = linked.encode_invite_token(&token) else {
                return failure(
                    &frame.id,
                    EnterpriseErrorCode::EnterpriseUnavailable.as_str(),
                );
            };
            success(
                &frame.id,
                &EnterpriseInviteResult {
                    revision: revision.get(),
                    invite: invite.as_str().to_owned(),
                    token: encoded,
                    fingerprint: token.fingerprint().as_str().to_owned(),
                    expires_at_ms: token.expires_at_ms.get(),
                },
            )
        }
        other => admin_failure(&frame.id, other),
    }
}

pub(super) async fn withdraw_invite(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    frame: RequestFrame,
) -> OutgoingMessage {
    let Ok(params) = serde_json::from_value::<EnterpriseWithdrawInviteParams>(frame.params) else {
        return failure(&frame.id, "invalid_request");
    };
    let Ok(invite) = InviteRef::parse(&params.invite) else {
        return failure(&frame.id, "invalid_request");
    };
    relay_revision(
        state,
        session,
        &frame.id,
        params.expected_revision,
        params.id_token.as_deref(),
        AdminChange::WithdrawInvite { invite },
    )
    .await
}

pub(super) async fn remove_org(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    frame: RequestFrame,
) -> OutgoingMessage {
    let Ok(params) = serde_json::from_value::<EnterpriseRemoveOrgParams>(frame.params) else {
        return failure(&frame.id, "invalid_request");
    };
    let Ok(organization) = OrganizationId::new(params.organization) else {
        return failure(&frame.id, "invalid_request");
    };
    relay_revision(
        state,
        session,
        &frame.id,
        params.expected_revision,
        params.id_token.as_deref(),
        AdminChange::RemoveOrg { organization },
    )
    .await
}

pub(super) async fn set_policy(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    frame: RequestFrame,
) -> OutgoingMessage {
    let Ok(params) = serde_json::from_value::<EnterpriseSetPolicyParams>(frame.params) else {
        return failure(&frame.id, "invalid_request");
    };
    relay_revision(
        state,
        session,
        &frame.id,
        params.expected_revision,
        params.id_token.as_deref(),
        AdminChange::SetPolicy {
            policy: domain_policy(&params.policy),
        },
    )
    .await
}

pub(super) async fn set_identity(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    frame: RequestFrame,
) -> OutgoingMessage {
    let Ok(params) = serde_json::from_value::<EnterpriseSetIdentityParams>(frame.params) else {
        return failure(&frame.id, "invalid_request");
    };
    let Some(identity) = domain_identity(&params.identity) else {
        return failure(&frame.id, "invalid_request");
    };
    relay_revision(
        state,
        session,
        &frame.id,
        params.expected_revision,
        params.id_token.as_deref(),
        AdminChange::SetIdentity { identity },
    )
    .await
}

pub(super) async fn admins_set(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    frame: RequestFrame,
) -> OutgoingMessage {
    let Ok(params) = serde_json::from_value::<EnterpriseAdminsSetParams>(frame.params) else {
        return failure(&frame.id, "invalid_request");
    };
    let Some(admins) = domain_admins(params.admins) else {
        return failure(&frame.id, "invalid_request");
    };
    relay_revision(
        state,
        session,
        &frame.id,
        params.expected_revision,
        params.id_token.as_deref(),
        AdminChange::SetAdmins { admins },
    )
    .await
}

pub(super) async fn person_rename(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    frame: RequestFrame,
) -> OutgoingMessage {
    let Ok(params) = serde_json::from_value::<EnterprisePersonRenameParams>(frame.params) else {
        return failure(&frame.id, "invalid_request");
    };
    let (Ok(person), Ok(display_name)) = (
        PersonId::new(params.person),
        nessa_auth::domain::PersonName::new(params.display_name),
    ) else {
        return failure(&frame.id, "invalid_request");
    };
    relay_revision(
        state,
        session,
        &frame.id,
        params.expected_revision,
        params.id_token.as_deref(),
        AdminChange::Rename {
            person,
            display_name,
        },
    )
    .await
}

pub(super) async fn person_suspend(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    frame: RequestFrame,
) -> OutgoingMessage {
    let Ok(params) = serde_json::from_value::<EnterprisePersonStandingParams>(frame.params) else {
        return failure(&frame.id, "invalid_request");
    };
    let Ok(person) = PersonId::new(params.person) else {
        return failure(&frame.id, "invalid_request");
    };
    relay_revision(
        state,
        session,
        &frame.id,
        params.expected_revision,
        params.id_token.as_deref(),
        AdminChange::Suspend { person },
    )
    .await
}

pub(super) async fn person_remove(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    frame: RequestFrame,
) -> OutgoingMessage {
    let Ok(params) = serde_json::from_value::<EnterprisePersonStandingParams>(frame.params) else {
        return failure(&frame.id, "invalid_request");
    };
    let Ok(person) = PersonId::new(params.person) else {
        return failure(&frame.id, "invalid_request");
    };
    relay_revision(
        state,
        session,
        &frame.id,
        params.expected_revision,
        params.id_token.as_deref(),
        AdminChange::Remove { person },
    )
    .await
}

pub(super) async fn person_restore(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    frame: RequestFrame,
) -> OutgoingMessage {
    let Ok(params) = serde_json::from_value::<EnterprisePersonStandingParams>(frame.params) else {
        return failure(&frame.id, "invalid_request");
    };
    let Ok(person) = PersonId::new(params.person) else {
        return failure(&frame.id, "invalid_request");
    };
    relay_revision(
        state,
        session,
        &frame.id,
        params.expected_revision,
        params.id_token.as_deref(),
        AdminChange::Restore { person },
    )
    .await
}

pub(super) async fn people(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    frame: RequestFrame,
) -> OutgoingMessage {
    let linked = match directory_link(state, session, &frame.id).await {
        Ok(linked) => linked,
        Err(refused) => return *refused,
    };
    let Ok(params) = serde_json::from_value::<EnterprisePeopleParams>(frame.params) else {
        return failure(&frame.id, "invalid_request");
    };
    if params.query.as_deref().is_some_and(|query| {
        query.len() > nessa_enterprise::application::MAX_ADMIN_PEOPLE_QUERY_BYTES
    }) {
        return failure(&frame.id, "invalid_request");
    }
    let after = match params.after {
        Some(raw) => match PersonId::new(raw) {
            Ok(id) => Some(id),
            Err(_) => return failure(&frame.id, "invalid_request"),
        },
        None => None,
    };
    let standing = match params.standing.as_deref() {
        Some("active") => Some(Standing::Active),
        Some("suspended") => Some(Standing::Suspended),
        Some("removed") => Some(Standing::Removed),
        Some(_) => return failure(&frame.id, "invalid_request"),
        None => None,
    };
    match linked
        .admin_people(
            session.context().principal_id(),
            params.query.as_deref(),
            after.as_ref(),
            standing,
        )
        .await
    {
        AdminPeopleAnswer::Page(page) => {
            let rows: Vec<EnterprisePeoplePerson> = page
                .people
                .into_iter()
                .map(|entry| EnterprisePeoplePerson {
                    person: entry.person.as_str().to_owned(),
                    name: entry.name.as_str().to_owned(),
                    email: entry.email.map(|email| email.as_str().to_owned()),
                    standing: entry.standing.as_str().to_owned(),
                    organizations: entry
                        .organizations
                        .into_iter()
                        .map(|org| EnterprisePeopleOrg {
                            organization: org.organization.as_str().to_owned(),
                            name: org.name.as_str().to_owned(),
                        })
                        .collect(),
                })
                .collect();
            let (people, whole) = within_frame(
                rows,
                nessa_enterprise::application::MAX_ADMIN_PEOPLE_PAGE,
                FRAME_ROOM.saturating_sub(256),
            );
            if !whole && people.is_empty() {
                return failure(&frame.id, "response_too_large");
            }
            let after = if whole {
                page.after.map(|id| id.as_str().to_owned())
            } else {
                people.last().map(|last| last.person.clone())
            };
            success(&frame.id, &EnterprisePeopleResult { people, after })
        }
        AdminPeopleAnswer::Refused(refusal) => failure_with_details(
            &frame.id,
            EnterpriseAdminErrorCode::EnterpriseRefused.as_str(),
            json!({ "refusal": refusal.as_str() }),
        ),
        AdminPeopleAnswer::Unavailable => failure(
            &frame.id,
            EnterpriseErrorCode::EnterpriseUnavailable.as_str(),
        ),
    }
}
