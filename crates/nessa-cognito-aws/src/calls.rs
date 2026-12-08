use std::{sync::Arc, time::Duration};

use nessa_aws::{
    transport::{host_of, SendError, SignedCalls},
    AwsCredentials,
};
use serde_json::Value;

use crate::answers::{refusal, Refusal};

pub const DEFAULT_CALL_TIMEOUT: Duration = Duration::from_secs(10);
pub(crate) const MAX_ANSWER_BYTES: usize = 1024 * 1024;
const SERVICE: &str = "cognito-idp";
const CONTENT_TYPE: &str = "application/x-amz-json-1.1";
const TARGET_PREFIX: &str = "AWSCognitoIdentityProviderService.";

pub const CALL_SPACING: Duration = Duration::from_millis(50);

pub(crate) struct Calls {
    post: SignedCalls,
    next_call: tokio::sync::Mutex<Option<nessa_timer::clock::Instant>>,
}

fn unavailable(what: &str) -> Refusal {
    Refusal::Unavailable(what.to_owned())
}

fn not_sent(error: SendError) -> Refusal {
    match error {
        SendError::Credentials(why) | SendError::NotConnected(why) | SendError::Lost(why) => {
            Refusal::Unavailable(why)
        }
        SendError::Clock => unavailable("no wall clock"),
    }
}

fn served_safely(endpoint: &str, host: &str) -> bool {
    let name = host.rsplit_once(':').map_or(host, |(name, port)| {
        if port.bytes().all(|byte| byte.is_ascii_digit()) {
            name
        } else {
            host
        }
    });
    endpoint.starts_with("https://") || matches!(name, "127.0.0.1" | "localhost" | "[::1]")
}

impl Calls {
    pub(crate) fn new(
        region: &str,
        endpoint: Option<&str>,
        credentials: Arc<dyn AwsCredentials>,
        call_timeout: Duration,
    ) -> Result<Self, String> {
        let endpoint = endpoint
            .map(str::to_owned)
            .unwrap_or_else(|| format!("https://cognito-idp.{region}.amazonaws.com"));
        let endpoint = endpoint.trim_end_matches('/').to_owned();
        if !host_of(&endpoint).is_some_and(|host| served_safely(&endpoint, host)) {
            return Err(format!(
                "{endpoint:?} is not a Cognito endpoint: https, or http on this machine"
            ));
        }
        let post = SignedCalls::new(
            SERVICE,
            &endpoint,
            region,
            credentials,
            Duration::from_secs(5),
            call_timeout,
        )?
        .reading_at_most(MAX_ANSWER_BYTES);
        Ok(Self {
            post,
            next_call: tokio::sync::Mutex::new(None),
        })
    }

    pub(crate) async fn call(
        &self,
        operation: &'static str,
        ask: &Value,
    ) -> Result<Vec<u8>, Refusal> {
        self.turn().await;
        let answer = self.send(operation, ask).await;
        match &answer {
            Ok(_) => tracing::debug!(call = operation, "cognito call"),
            Err(refused) => tracing::warn!(call = operation, ?refused, "cognito call refused"),
        }
        answer
    }

    async fn turn(&self) {
        let mut next_call = self.next_call.lock().await;
        if let Some(at) = *next_call {
            nessa_timer::clock::sleep_until(at).await;
        }
        *next_call = Some(nessa_timer::clock::now() + CALL_SPACING);
    }

    async fn send(&self, operation: &'static str, ask: &Value) -> Result<Vec<u8>, Refusal> {
        let body = serde_json::to_vec(ask).map_err(|_| unavailable("the request is unwritable"))?;
        let target = format!("{TARGET_PREFIX}{operation}");
        let answer = self
            .post
            .post(operation, CONTENT_TYPE, Some(&target), &body)
            .await
            .map_err(not_sent)?;
        if answer.is_success() {
            Ok(answer.body)
        } else {
            Err(refusal(answer.status, &answer.body))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spec_idp_005_only_https_or_this_machine_is_called() {
        for (endpoint, safe) in [
            ("https://cognito-idp.us-west-2.amazonaws.com", true),
            ("http://127.0.0.1:4010", true),
            ("http://localhost:4010", true),
            ("http://[::1]:4010", true),
            ("http://cognito-idp.us-west-2.amazonaws.com", false),
            ("http://127.0.0.1.example.com:80", false),
            ("ftp://127.0.0.1", false),
            ("https://user@evil.example", false),
            ("https://cognito-idp.us-west-2.amazonaws.com/path", false),
        ] {
            let safely = host_of(endpoint).is_some_and(|host| served_safely(endpoint, host));
            assert_eq!(safely, safe, "{endpoint}");
        }
    }
}
