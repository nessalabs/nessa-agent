use std::{sync::Arc, time::Duration};

use nessa_aws::{
    endpoint_host, install_tls_backend,
    sigv4::{self, Request, Signing},
    AwsCredentials,
};
use serde_json::Value;

use crate::answers::{refusal, Refusal};

pub const DEFAULT_CALL_TIMEOUT: Duration = Duration::from_secs(10);
pub(crate) const MAX_ANSWER_BYTES: usize = 1024 * 1024;
const SERVICE: &str = "cognito-idp";
const CONTENT_TYPE: &str = "application/x-amz-json-1.1";
const TARGET_PREFIX: &str = "AWSCognitoIdentityProviderService.";

pub(crate) struct Calls {
    client: reqwest::Client,
    endpoint: String,
    host: String,
    region: String,
    credentials: Arc<dyn AwsCredentials>,
}

fn unavailable(what: &str) -> Refusal {
    Refusal::Unavailable(what.to_owned())
}

fn lost(error: &reqwest::Error) -> Refusal {
    unavailable(if error.is_timeout() {
        "the call timed out"
    } else if error.is_connect() {
        "could not connect"
    } else {
        "the call failed"
    })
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

async fn bounded(mut answer: reqwest::Response) -> Result<Vec<u8>, Refusal> {
    let too_long = || unavailable("the answer is longer than this gateway reads");
    if answer
        .content_length()
        .is_some_and(|length| length > MAX_ANSWER_BYTES as u64)
    {
        return Err(too_long());
    }
    let mut body = Vec::new();
    while let Some(chunk) = answer.chunk().await.map_err(|error| lost(&error))? {
        if body.len() + chunk.len() > MAX_ANSWER_BYTES {
            return Err(too_long());
        }
        body.extend_from_slice(&chunk);
    }
    Ok(body)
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
        let host = endpoint_host(&endpoint)
            .filter(|host| served_safely(&endpoint, host))
            .ok_or_else(|| {
                format!("{endpoint:?} is not a Cognito endpoint: https, or http on this machine")
            })?
            .to_owned();
        install_tls_backend();
        let client = reqwest::Client::builder()
            .connect_timeout(call_timeout.min(Duration::from_secs(5)))
            .timeout(call_timeout)
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .map_err(|error| format!("http client: {error}"))?;
        Ok(Self {
            client,
            endpoint,
            host,
            region: region.to_owned(),
            credentials,
        })
    }

    pub(crate) async fn call(
        &self,
        operation: &'static str,
        ask: &Value,
    ) -> Result<Vec<u8>, Refusal> {
        let answer = self.send(operation, ask).await;
        match &answer {
            Ok(_) => tracing::debug!(call = operation, "cognito call"),
            Err(refused) => tracing::warn!(call = operation, ?refused, "cognito call refused"),
        }
        answer
    }

    async fn send(&self, operation: &'static str, ask: &Value) -> Result<Vec<u8>, Refusal> {
        let body = serde_json::to_vec(ask).map_err(|_| unavailable("the request is unwritable"))?;
        let keys = self
            .credentials
            .keys()
            .await
            .map_err(|error| Refusal::Unavailable(error.to_string()))?;
        let amz_date = nessa_timer::clock::wall_now()
            .duration_since(std::time::UNIX_EPOCH)
            .ok()
            .and_then(|since| i64::try_from(since.as_secs()).ok())
            .and_then(sigv4::amz_date)
            .ok_or_else(|| unavailable("no wall clock"))?;
        let target = format!("{TARGET_PREFIX}{operation}");
        let mut headers = vec![
            ("content-type", CONTENT_TYPE),
            ("host", self.host.as_str()),
            ("x-amz-date", amz_date.as_str()),
            ("x-amz-target", target.as_str()),
        ];
        if let Some(token) = keys.session_token.as_ref() {
            headers.push(("x-amz-security-token", token.expose()));
        }
        let authorization = sigv4::authorization(
            &Signing {
                access_key: &keys.access_key,
                secret_key: keys.secret_key.expose(),
                region: &self.region,
                service: SERVICE,
                amz_date: &amz_date,
            },
            &Request {
                method: "POST",
                path: "/",
                query: "",
                headers: &headers,
                payload: &body,
            },
        );
        let mut request = self
            .client
            .post(format!("{}/", self.endpoint))
            .header("authorization", authorization)
            .body(body);
        for (name, value) in headers.iter().filter(|(name, _)| *name != "host") {
            request = request.header(*name, *value);
        }
        let answer = request.send().await.map_err(|error| lost(&error))?;
        let status = answer.status();
        let bytes = bounded(answer).await?;
        if status.is_success() {
            Ok(bytes)
        } else {
            Err(refusal(status.as_u16(), &bytes))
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
            let safely = endpoint_host(endpoint).is_some_and(|host| served_safely(endpoint, host));
            assert_eq!(safely, safe, "{endpoint}");
        }
    }
}
