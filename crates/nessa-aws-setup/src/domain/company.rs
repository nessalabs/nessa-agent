#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CompanySignIn {
    pub issuer: String,
    pub client_id: String,
}

const MAX_ISSUER_BYTES: usize = 512;
const MAX_CLIENT_ID_BYTES: usize = 256;

fn spelled_with(text: &str, also: &[u8]) -> bool {
    text.bytes()
        .all(|byte| byte.is_ascii_alphanumeric() || also.contains(&byte))
}

pub fn is_issuer(text: &str) -> bool {
    text.len() <= MAX_ISSUER_BYTES
        && text.strip_prefix("https://").is_some_and(|rest| {
            !rest.is_empty() && !rest.starts_with('/') && spelled_with(rest, b"%+./:_~-")
        })
}

pub fn is_client_id(text: &str) -> bool {
    !text.is_empty() && text.len() <= MAX_CLIENT_ID_BYTES && spelled_with(text, b"._:/@-")
}

pub fn same_issuer(typed: &str, says: &str) -> bool {
    typed.trim_end_matches('/') == says.trim_end_matches('/')
}
