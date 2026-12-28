use nessa_auth_ports::application::session::AuthenticatedSession;
use nessa_contract_cloud::limits::MAX_CLOUD_REQUEST_ID_BYTES;
use nessa_product_values::{MAX_CURSOR_BYTES, MAX_WIRE_INTEGER};

use crate::nessa_cloud::application::CloudCaller;

pub(super) fn is_a_request_id(text: &str) -> bool {
    (1..=MAX_CLOUD_REQUEST_ID_BYTES).contains(&text.len())
}

pub(super) fn is_a_token(text: &str, most: usize) -> bool {
    (1..=most).contains(&text.len())
        && text
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-'))
}

pub(super) fn is_a_cursor(cursor: Option<&str>) -> bool {
    cursor.is_none_or(|cursor| is_a_token(cursor, MAX_CURSOR_BYTES))
}

pub(super) fn carried(number: u64) -> Option<u64> {
    (number <= MAX_WIRE_INTEGER).then_some(number)
}

pub(super) fn cloud_caller(session: &AuthenticatedSession) -> CloudCaller {
    let context = session.context();
    CloudCaller {
        organization_id: context.organization_id().as_str().to_owned(),
        principal_id: context.principal_id().as_str().to_owned(),
        credential_id: context.credential_id().as_str().to_owned(),
    }
}
