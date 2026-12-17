use super::socket::{failure, failure_with_details, success};
use super::state::ProductRouteState;
use crate::enterprise::application::{
    status_of, Asked, EnterpriseStatus, Left, Passed, MAX_STATUS_ORGANIZATIONS,
};
use crate::enterprise::publication::rule_of;
use nessa_auth::application::org_publication::{LeaveRequest, RuleChangeError, RuleChangeRequest};
use nessa_auth::application::ports::AccessError;
use nessa_auth::application::session::{AuthenticatedSession, ReadCurrentSession};
use nessa_auth::domain::{DirectoryListing, MembershipRole, OrganizationRule};
use nessa_enterprise::domain::{OrgPolicy, OrgState, Refusal};
use nessa_protocol::product::generated::{
    EnterpriseErrorCode, EnterpriseLeaveErrorCode, EnterpriseLeaveResult, EnterpriseOrganization,
    EnterpriseRole, EnterpriseStatusResult, EnterpriseViewAge, OrgDirectoryListing,
    OrgPolicyErrorCode, OrgPolicyGetResult, OrgPolicySetParams, OrgPolicySetResult, OrgRule,
};
use nessa_protocol::protocol::{OutgoingMessage, RequestFrame, MAX_PAYLOAD_BYTES};
use serde_json::json;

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
        Err(AccessError::Unavailable | AccessError::Unsupported) => {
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
