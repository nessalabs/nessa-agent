use nessa_auth::application::session::AuthenticatedSession;

use crate::nessa_cloud::application::CloudCaller;

pub(super) const MAX_WIRE_INTEGER: u64 = 9_007_199_254_740_991;
pub(super) const MOST_CURSOR_BYTES: usize = 512;

pub(super) fn is_a_token(text: &str, most: usize) -> bool {
    (1..=most).contains(&text.len())
        && text
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-'))
}

pub(super) fn is_a_cursor(cursor: Option<&str>) -> bool {
    cursor.is_none_or(|cursor| is_a_token(cursor, MOST_CURSOR_BYTES))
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
