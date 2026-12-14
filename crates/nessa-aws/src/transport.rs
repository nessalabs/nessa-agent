use std::{sync::Arc, time::Duration};

use crate::{
    credentials::wall_ms,
    install_tls_backend,
    sigv4::{self, Request, Signing},
    AwsCredentials,
};

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum SendError {
    Credentials(String),
    Clock,
    NotConnected(String),
    Lost(String),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Answered {
    pub status: u16,
    pub body: Vec<u8>,
}

impl Answered {
    pub fn is_success(&self) -> bool {
        (200..300).contains(&self.status)
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AwsEndpoint {
    origin: String,
    host: String,
    default_port: u16,
}

impl AwsEndpoint {
    pub fn parse(endpoint: &str) -> Result<Self, String> {
        let invalid = || format!("{endpoint:?} is not an AWS endpoint");
        if endpoint.is_empty()
            || endpoint.bytes().any(|byte| {
                byte == b'@'
                    || byte == b'\\'
                    || byte.is_ascii_control()
                    || byte.is_ascii_whitespace()
            })
        {
            return Err(invalid());
        }
        let trimmed = endpoint.trim_end_matches('/');
        if trimmed.ends_with(':') {
            return Err(invalid());
        }
        let parsed = reqwest::Url::parse(endpoint).map_err(|_| invalid())?;
        let default_port = match parsed.scheme() {
            "https" => 443,
            "http" => 80,
            _ => return Err(invalid()),
        };
        if !parsed.username().is_empty()
            || parsed.password().is_some()
            || parsed.query().is_some()
            || parsed.fragment().is_some()
            || !matches!(parsed.path(), "" | "/")
        {
            return Err(invalid());
        }
        let host_name = parsed
            .host_str()
            .filter(|name| !name.is_empty())
            .ok_or_else(invalid)?;
        if parsed.scheme() == "http" && !matches!(host_name, "127.0.0.1" | "localhost" | "[::1]") {
            return Err(invalid());
        }
        let host = match parsed.port() {
            Some(0) => return Err(invalid()),
            Some(port) => format!("{host_name}:{port}"),
            None => host_name.to_owned(),
        };
        Ok(Self {
            origin: parsed.origin().ascii_serialization(),
            host,
            default_port,
        })
    }

    pub fn origin(&self) -> &str {
        &self.origin
    }

    pub fn host(&self) -> &str {
        &self.host
    }

    pub fn default_port(&self) -> u16 {
        self.default_port
    }
}

fn error_kind(error: &reqwest::Error) -> String {
    let kind = if error.is_timeout() {
        "timed out"
    } else if error.is_connect() {
        "could not connect"
    } else if error.is_body() || error.is_decode() {
        "the answer was cut"
    } else if error.is_request() {
        "the request failed"
    } else {
        "the call failed"
    };
    kind.to_owned()
}

pub struct SignedCalls {
    client: reqwest::Client,
    service: String,
    endpoint: String,
    host: String,
    region: String,
    credentials: Arc<dyn AwsCredentials>,
    answer_limit: Option<usize>,
}

async fn read_within(
    mut answer: reqwest::Response,
    limit: Option<usize>,
) -> Result<Vec<u8>, SendError> {
    let Some(limit) = limit else {
        return answer
            .bytes()
            .await
            .map(|body| body.to_vec())
            .map_err(|error| SendError::Lost(error_kind(&error)));
    };
    let too_long = || SendError::Lost("the answer is longer than the caller reads".to_owned());
    if answer
        .content_length()
        .is_some_and(|length| length > limit as u64)
    {
        return Err(too_long());
    }
    let mut body = Vec::new();
    while let Some(chunk) = answer
        .chunk()
        .await
        .map_err(|error| SendError::Lost(error_kind(&error)))?
    {
        if body.len() + chunk.len() > limit {
            return Err(too_long());
        }
        body.extend_from_slice(&chunk);
    }
    Ok(body)
}

impl SignedCalls {
    pub fn new(
        service: &str,
        endpoint: &str,
        region: &str,
        credentials: Arc<dyn AwsCredentials>,
        connect_timeout: Duration,
        call_timeout: Duration,
    ) -> Result<Self, String> {
        install_tls_backend();
        let parsed = AwsEndpoint::parse(endpoint)?;
        let client = reqwest::Client::builder()
            .connect_timeout(connect_timeout.min(call_timeout))
            .timeout(call_timeout)
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .map_err(|error| format!("http client: {error}"))?;
        Ok(Self {
            client,
            service: service.to_owned(),
            endpoint: parsed.origin().to_owned(),
            host: parsed.host().to_owned(),
            region: region.to_owned(),
            credentials,
            answer_limit: None,
        })
    }

    pub fn reading_at_most(mut self, bytes: usize) -> Self {
        self.answer_limit = Some(bytes);
        self
    }

    pub async fn post(
        &self,
        call: &str,
        content_type: &str,
        target: Option<&str>,
        body: &[u8],
    ) -> Result<Answered, SendError> {
        self.send(
            call,
            &Sent {
                method: reqwest::Method::POST,
                path: "/",
                query: "",
                content_type: Some(content_type),
                target,
                body,
            },
        )
        .await
    }

    pub async fn get(&self, call: &str, path: &str, query: &str) -> Result<Answered, SendError> {
        self.send(
            call,
            &Sent {
                method: reqwest::Method::GET,
                path,
                query,
                content_type: None,
                target: None,
                body: &[],
            },
        )
        .await
    }

    async fn send(&self, call: &str, sent: &Sent<'_>) -> Result<Answered, SendError> {
        let keys = self
            .credentials
            .keys()
            .await
            .map_err(|error| SendError::Credentials(error.0))?;
        let amz_date = sigv4::amz_date(i64::try_from(wall_ms() / 1000).unwrap_or(i64::MAX))
            .ok_or(SendError::Clock)?;
        let mut headers = vec![
            ("host", self.host.as_str()),
            ("x-amz-date", amz_date.as_str()),
        ];
        if let Some(content_type) = sent.content_type {
            headers.push(("content-type", content_type));
        }
        if let Some(target) = sent.target {
            headers.push(("x-amz-target", target));
        }
        if let Some(token) = &keys.session_token {
            headers.push(("x-amz-security-token", token.expose()));
        }
        let authorization = sigv4::authorization(
            &Signing {
                access_key: &keys.access_key,
                secret_key: keys.secret_key.expose(),
                region: &self.region,
                service: &self.service,
                amz_date: &amz_date,
            },
            &Request {
                method: sent.method.as_str(),
                path: sent.path,
                query: sent.query,
                headers: &headers,
                payload: sent.body,
            },
        );
        let asked = if sent.query.is_empty() {
            format!("{}{}", self.endpoint, sent.path)
        } else {
            format!("{}{}?{}", self.endpoint, sent.path, sent.query)
        };
        let mut request = self
            .client
            .request(sent.method.clone(), asked)
            .header("authorization", authorization);
        if !sent.body.is_empty() || sent.method == reqwest::Method::POST {
            request = request.body(sent.body.to_vec());
        }
        for (name, value) in headers {
            if name != "host" {
                request = request.header(name, value);
            }
        }
        let failed = |error: reqwest::Error| {
            let kind = error_kind(&error);
            tracing::debug!(service = self.service, call, "aws call failed: {kind}");
            if error.is_connect() || error.is_builder() {
                SendError::NotConnected(kind)
            } else {
                SendError::Lost(kind)
            }
        };
        let answer = request.send().await.map_err(failed)?;
        let status = answer.status().as_u16();
        let body = read_within(answer, self.answer_limit).await?;
        tracing::debug!(service = self.service, call, status, "aws call");
        Ok(Answered { status, body })
    }
}

struct Sent<'a> {
    method: reqwest::Method,
    path: &'a str,
    query: &'a str,
    content_type: Option<&'a str>,
    target: Option<&'a str>,
    body: &'a [u8],
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{AwsKeys, SecretValue, StaticKeys};

    fn host_of(endpoint: &str) -> Option<String> {
        AwsEndpoint::parse(endpoint)
            .ok()
            .map(|parsed| parsed.host().to_owned())
    }

    #[test]
    fn an_endpoint_names_its_host_without_the_default_port() {
        assert_eq!(
            host_of("https://ec2.us-east-1.amazonaws.com").as_deref(),
            Some("ec2.us-east-1.amazonaws.com")
        );
        assert_eq!(
            host_of("https://kms.example:443").as_deref(),
            Some("kms.example")
        );
        assert_eq!(host_of("http://127.0.0.1:80").as_deref(), Some("127.0.0.1"));
        assert_eq!(
            host_of("http://127.0.0.1:443").as_deref(),
            Some("127.0.0.1:443")
        );
        assert_eq!(
            host_of("http://127.0.0.1:4010").as_deref(),
            Some("127.0.0.1:4010")
        );
        assert_eq!(
            host_of("HTTP://LOCALHOST:4566").as_deref(),
            Some("localhost:4566")
        );
        assert_eq!(host_of("ec2.amazonaws.com"), None);
        assert_eq!(host_of("https://user@evil"), None);
        assert_eq!(host_of("https://kms.example/path"), None);
        assert_eq!(host_of("http://localhost:"), None);
        assert_eq!(host_of("http://127.0.0.1:0"), None);
        assert_eq!(host_of("https://kms.example:0"), None);
        assert_eq!(host_of("https://kms.example\\injected"), None);
        assert_eq!(host_of("https://kms.example\r\nX-Foo:bar"), None);
    }

    #[test]
    fn non_loopback_http_endpoints_are_refused() {
        for (endpoint, safe) in [
            ("https://kms.us-east-1.amazonaws.com", true),
            ("http://127.0.0.1:4566", true),
            ("http://127.0.0.1", true),
            ("http://localhost:4566", true),
            ("http://LOCALHOST:4566", true),
            ("http://[::1]:4566", true),
            ("http://kms.us-east-1.amazonaws.com", false),
            ("http://127.0.0.1.example:4566", false),
            ("http://127.0.0.2:4566", false),
            ("http://10.0.0.5:4566", false),
            ("http://localhost:", false),
            ("http://127.0.0.1:0", false),
            ("https://kms.example:0", false),
            ("https://kms.example\\injected", false),
            ("https://kms.example\r\nX-Foo:bar", false),
            ("https://:pass@kms.example", false),
            ("https://@kms.example", false),
            ("http://@127.0.0.1:4566", false),
            ("http://127.0.0.1:4566#frag", false),
        ] {
            assert_eq!(AwsEndpoint::parse(endpoint).is_ok(), safe, "{endpoint}");
        }
        assert_eq!(
            AwsEndpoint::parse("http://127.0.0.1")
                .unwrap()
                .default_port(),
            80
        );
        assert_eq!(
            AwsEndpoint::parse("https://kms.us-east-1.amazonaws.com")
                .unwrap()
                .default_port(),
            443
        );
        let keys = Arc::new(StaticKeys(AwsKeys {
            access_key: "test".into(),
            secret_key: SecretValue::new("secret"),
            session_token: None,
            expires_at_ms: None,
        }));
        assert!(SignedCalls::new(
            "kms",
            "http://kms.example",
            "us-east-1",
            keys.clone(),
            Duration::from_secs(1),
            Duration::from_secs(1),
        )
        .is_err());
        assert!(SignedCalls::new(
            "kms",
            "http://127.0.0.1:4566",
            "us-east-1",
            keys,
            Duration::from_secs(1),
            Duration::from_secs(1),
        )
        .is_ok());
    }
}
