use super::socket::{failure, success};
use super::state::ProductRouteState;
use crate::enterprise::application::{status_of, EnterpriseStatus, MAX_STATUS_ORGANIZATIONS};
use nessa_auth::application::ports::AccessError;
use nessa_auth::application::session::{AuthenticatedSession, ReadCurrentSession};
use nessa_auth::domain::MembershipRole;
use nessa_enterprise::domain::OrgState;
use nessa_protocol::product::generated::{
    EnterpriseErrorCode, EnterpriseOrganization, EnterpriseRole, EnterpriseStatusResult,
    EnterpriseViewAge,
};
use nessa_protocol::protocol::{OutgoingMessage, RequestFrame};

pub(super) async fn status(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    frame: RequestFrame,
) -> OutgoingMessage {
    let Some(link) = state.accounts.enterprise.clone() else {
        return failure(
            &frame.id,
            EnterpriseErrorCode::EnterpriseNotConfigured.as_str(),
        );
    };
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
    match status_of(&link, organization_admin, state.clock.unix_milliseconds()) {
        Some(status) => success(&frame.id, &result(status)),
        None => failure(
            &frame.id,
            EnterpriseErrorCode::EnterpriseUnavailable.as_str(),
        ),
    }
}

fn result(status: EnterpriseStatus) -> EnterpriseStatusResult {
    let complete = status.organizations.len() <= MAX_STATUS_ORGANIZATIONS;
    EnterpriseStatusResult {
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
        organizations: status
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
            .collect(),
        complete,
        view: EnterpriseViewAge {
            revision: status.revision,
            issued_at_ms: status.issued_at_ms,
            age_ms: status.age_ms,
            max_age_ms: status.max_age_ms,
            fresh: status.fresh,
        },
    }
}

#[cfg(test)]
#[path = "enterprise_tests.rs"]
mod tests;
