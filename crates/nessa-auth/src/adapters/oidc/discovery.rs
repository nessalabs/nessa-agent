use crate::adapters::provider_json;
use serde::Deserialize;

pub const DISCOVERY: &str = "/.well-known/openid-configuration";

#[derive(Clone, Debug, Deserialize, Eq, PartialEq)]
pub struct Discovery {
    pub issuer: String,
    pub jwks_uri: String,
    authorization_endpoint: Option<String>,
    token_endpoint: Option<String>,
}

impl Discovery {
    pub fn read(bytes: &[u8]) -> Option<Self> {
        provider_json::decode_as(bytes)
    }

    pub fn signs_people_in(&self) -> bool {
        self.authorization_endpoint.is_some() && self.token_endpoint.is_some()
    }
}

pub fn discovery_url(issuer: &str) -> String {
    format!("{}{DISCOVERY}", issuer.trim_end_matches('/'))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_description_without_what_a_sign_in_needs_is_not_one() {
        let whole = br#"{"issuer":"https://a","jwks_uri":"https://a/k","authorization_endpoint":"https://a/a","token_endpoint":"https://a/t"}"#;
        assert!(Discovery::read(whole).unwrap().signs_people_in());
        let keys_only = br#"{"issuer":"https://a","jwks_uri":"https://a/k"}"#;
        assert!(!Discovery::read(keys_only).unwrap().signs_people_in());
        for text in [
            r#"{"issuer":"https://a"}"#,
            r#"{"jwks_uri":"https://a/k"}"#,
            r#"{"issuer":"https://a","issuer":"https://a","jwks_uri":"https://a/k"}"#,
            "[]",
        ] {
            assert_eq!(Discovery::read(text.as_bytes()), None, "{text}");
        }
        assert_eq!(
            discovery_url("https://a/"),
            "https://a/.well-known/openid-configuration"
        );
    }
}
