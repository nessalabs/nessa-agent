use super::state::ProductRouteState;
use crate::conversation::application::{AdmitOwnerPhoneReader, OwnerPhoneReader};
use nessa_auth::application::session::AuthenticatedSession;
use nessa_product_values::SharedRefusal;
use nessa_session_view::read_scope::ReadRefusal;

pub(super) async fn current(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
) -> Result<Option<OwnerPhoneReader>, &'static str> {
    AdmitOwnerPhoneReader {
        purposes: state.owner_phone.purpose.as_ref(),
        holding: state.owner_phone.receivers.as_deref(),
        clock: state.clock.as_ref(),
        gateway: &state.gateway,
        policy: state.owner_phone.policy.clone(),
        access_policy: state.reads.conversation_access.clone(),
    }
    .execute(session)
    .await
    .map_err(refusal_code)
}

fn refusal_code(refusal: ReadRefusal) -> &'static str {
    match refusal {
        ReadRefusal::Unverifiable => "busy",
        ReadRefusal::Unauthorized => "not_signed_in",
        _ => "not_allowed",
    }
}

pub(super) fn refusal_of_code(code: &'static str) -> ReadRefusal {
    match code {
        code if SharedRefusal::passes(code) => ReadRefusal::Unverifiable,
        "not_signed_in" => ReadRefusal::Unauthorized,
        _ => ReadRefusal::Forbidden,
    }
}

#[cfg(test)]
#[path = "../../tests/conversation/owner_phone_routes.rs"]
pub(super) mod routes_tests;
