use nessa_contract_cloud::limits::MAX_CLOUD_REQUEST_ID_BYTES;
use zeroize::Zeroizing;

use crate::methods::asked::{is_a_cursor, is_a_token};
use crate::methods::refusal::Refusal;

fn fitting<T>(fits: bool, value: T) -> Result<T, Refusal> {
    fits.then_some(value).ok_or(Refusal::INVALID)
}

pub(super) fn a_request_id(text: String) -> Result<String, Refusal> {
    fitting((1..=MAX_CLOUD_REQUEST_ID_BYTES).contains(&text.len()), text)
}

pub(super) fn an_id(text: String) -> Result<String, Refusal> {
    fitting(is_a_token(&text, 64), text)
}

pub(super) fn a_cursor(cursor: Option<String>) -> Result<Option<String>, Refusal> {
    fitting(is_a_cursor(cursor.as_deref()), cursor)
}

pub(super) fn a_version(version: u64) -> Result<u32, Refusal> {
    let version = u32::try_from(version).map_err(|_| Refusal::INVALID)?;
    fitting(version > 0, version)
}

pub(super) fn a_number(text: String) -> Result<String, Refusal> {
    let fits = text.len() == 6 && text.bytes().all(|byte| byte.is_ascii_digit());
    fitting(fits, text)
}

pub(super) fn a_code(text: String) -> Result<Zeroizing<String>, Refusal> {
    let text = Zeroizing::new(text);
    let fits = (16..=64).contains(&text.len())
        && text
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b' ' || byte == b'-');
    fitting(fits, text)
}

pub(super) fn a_code_if_any(text: Option<String>) -> Result<Option<Zeroizing<String>>, Refusal> {
    text.map(a_code).transpose()
}
