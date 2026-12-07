use std::{sync::Arc, time::Duration};

use crate::{
    query::{api_error, plain, unreadable, CallError},
    sigv4,
    transport::SignedCalls,
    xml::{self, Element},
    AwsCredentials,
};

const ANSWER_BYTES: usize = 1 << 20;

pub struct RestXmlApi {
    calls: SignedCalls,
}

fn is_path(path: &str) -> bool {
    path.starts_with('/')
        && !path
            .split('/')
            .any(|segment| segment == "." || segment == "..")
        && path
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"/-_.".contains(&byte))
}

impl RestXmlApi {
    pub fn new(
        service: &str,
        endpoint: &str,
        region: &str,
        credentials: Arc<dyn AwsCredentials>,
        call_timeout: Duration,
    ) -> Result<Self, CallError> {
        plain(region, "an AWS region")?;
        SignedCalls::new(
            service,
            endpoint,
            region,
            credentials,
            Duration::from_secs(10),
            call_timeout,
        )
        .map(|calls| Self {
            calls: calls.reading_at_most(ANSWER_BYTES),
        })
        .map_err(CallError::NotSent)
    }

    pub async fn get(
        &self,
        call: &str,
        path: &str,
        pairs: &[(String, String)],
    ) -> Result<Element, CallError> {
        if !is_path(path) {
            return Err(CallError::NotSent(format!("{path:?} is not a path")));
        }
        let answer = self.calls.get(call, path, &sigv4::form(pairs)).await?;
        let text = String::from_utf8_lossy(&answer.body);
        if !answer.is_success() {
            return Err(api_error(answer.status, &text));
        }
        xml::parse(&text).ok_or_else(|| unreadable(call))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_is_plain_segments_only() {
        assert!(is_path("/2013-04-01/hostedzonesbyname"));
        assert!(is_path("/2013-04-01/hostedzone/Z0123/rrset"));
        assert!(!is_path("2013-04-01"));
        assert!(!is_path("/a?b=c"));
        assert!(!is_path("/a b"));
        assert!(!is_path("/a%2Fb"));
        assert!(!is_path("/a/../b"));
        assert!(!is_path("/a/./b"));
    }
}
