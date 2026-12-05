use super::socket::{failure, failure_with_details, success};
use super::state::ProductRouteState;
use nessa_auth::application::people_admin::{PersonAdminError, PersonRenameRequest};
use nessa_auth::application::session::AuthenticatedSession;
use nessa_auth::domain::{PersonName, PrincipalId};
use nessa_protocol::product::generated::{PersonRenameParams, PersonRenameResult};
use nessa_protocol::protocol::{OutgoingMessage, RequestFrame};
use serde_json::json;

pub(super) async fn dispatch(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    frame: RequestFrame,
) -> OutgoingMessage {
    let Some(people) = state.accounts.people.as_ref() else {
        return failure(&frame.id, "person_store_unavailable");
    };
    let Some((revision, person, name)) = serde_json::from_value::<PersonRenameParams>(frame.params)
        .ok()
        .and_then(|params| {
            Some((
                params.revision,
                PrincipalId::new(params.principal_id).ok()?,
                PersonName::new(params.display_name).ok()?,
            ))
        })
    else {
        return failure(&frame.id, "invalid_request");
    };
    let request = PersonRenameRequest {
        organization: session.context().organization_id().clone(),
        initiator: session.context().principal_id().clone(),
        base_revision: revision,
        person,
        name,
        at: state.clock.unix_seconds(),
    };
    match people.rename(request).await {
        Ok(revision) => success(&frame.id, &PersonRenameResult { revision }),
        Err(PersonAdminError::RevisionConflict { revision }) => failure_with_details(
            &frame.id,
            "revision_conflict",
            json!({ "revision": revision }),
        ),
        Err(PersonAdminError::NotFound) => failure(&frame.id, "person_not_found"),
        Err(PersonAdminError::Capacity) => failure(&frame.id, "person_capacity"),
        Err(PersonAdminError::Unavailable) => failure(&frame.id, "person_store_unavailable"),
    }
}

#[cfg(test)]
#[path = "../../tests/product/people.rs"]
mod tests;
