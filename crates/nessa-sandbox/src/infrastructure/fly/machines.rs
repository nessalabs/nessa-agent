use std::{collections::BTreeMap, time::Duration};

use reqwest::{Method, StatusCode};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::application::SecretValue;

pub struct MachinesApi {
    client: reqwest::Client,
    base: String,
    app: String,
    token: SecretValue,
    call_timeout: Duration,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Machine {
    pub id: String,
    #[serde(default)]
    pub state: String,
    #[serde(default)]
    pub created_at: String,
    #[serde(default)]
    pub config: MachineConfig,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct MachineConfig {
    #[serde(default)]
    pub metadata: BTreeMap<String, String>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct ExecAnswer {
    #[serde(default)]
    pub exit_code: i64,
    #[serde(default)]
    pub stdout: String,
    #[serde(default)]
    pub stderr: String,
}

#[derive(Serialize)]
struct ExecRequest<'a> {
    command: &'a [String],
    timeout: u64,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum CallError {
    NotSent(String),
    Lost(String),
    Status(u16, String),
}

fn reason(body: &str) -> String {
    let text = serde_json::from_str::<Value>(body)
        .ok()
        .and_then(|value| {
            value
                .get("error")
                .and_then(Value::as_str)
                .map(str::to_owned)
        })
        .unwrap_or_else(|| body.to_owned());
    text.chars().take(200).collect()
}

pub fn install_tls_backend() {
    if rustls::crypto::CryptoProvider::get_default().is_none() {
        let _ = rustls::crypto::ring::default_provider().install_default();
    }
}

fn path_part(text: &str) -> Result<&str, CallError> {
    let plain = !text.is_empty()
        && text.len() <= 64
        && text
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-');
    if plain {
        Ok(text)
    } else {
        Err(CallError::NotSent(format!("{text:?} is not a Fly name")))
    }
}

impl MachinesApi {
    pub fn new(
        base: &str,
        app: &str,
        token: SecretValue,
        call_timeout: Duration,
    ) -> Result<Self, CallError> {
        install_tls_backend();
        path_part(app)?;
        let client = reqwest::Client::builder()
            .connect_timeout(call_timeout.min(Duration::from_secs(10)))
            .timeout(call_timeout)
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .map_err(|error| CallError::NotSent(format!("http client: {error}")))?;
        Ok(Self {
            client,
            base: base.trim_end_matches('/').to_owned(),
            app: app.to_owned(),
            token,
            call_timeout,
        })
    }

    fn url(&self, rest: &str) -> String {
        format!("{}/v1/apps/{}/machines{rest}", self.base, self.app)
    }

    async fn call(
        &self,
        method: Method,
        url: String,
        query: &[(&str, &str)],
        body: Option<Value>,
        timeout: Option<Duration>,
    ) -> Result<String, CallError> {
        let shown = format!("{method} {}", url.trim_start_matches(&self.base));
        let mut request = self
            .client
            .request(method, url)
            .bearer_auth(self.token.expose())
            .query(query);
        if let Some(body) = body {
            request = request.json(&body);
        }
        if let Some(timeout) = timeout {
            request = request.timeout(timeout);
        }
        let response = request.send().await.map_err(|error| {
            tracing::debug!(call = %shown, "fly call failed: {}", error_kind(&error));
            if error.is_connect() || error.is_builder() {
                CallError::NotSent(error_kind(&error))
            } else {
                CallError::Lost(error_kind(&error))
            }
        })?;
        let status = response.status();
        let text = response
            .text()
            .await
            .map_err(|error| CallError::Lost(error_kind(&error)))?;
        tracing::debug!(call = %shown, status = status.as_u16(), "fly call");
        if status.is_success() {
            Ok(text)
        } else {
            Err(CallError::Status(status.as_u16(), reason(&text)))
        }
    }

    fn decode<T: for<'de> Deserialize<'de>>(text: &str) -> Result<T, CallError> {
        serde_json::from_str(text)
            .map_err(|error| CallError::Lost(format!("unreadable answer: {error}")))
    }

    pub async fn list(
        &self,
        key: &str,
        value: &str,
        include_deleted: bool,
    ) -> Result<Vec<Machine>, CallError> {
        let filter = format!("metadata.{key}");
        let deleted = if include_deleted { "true" } else { "false" };
        let text = self
            .call(
                Method::GET,
                self.url(""),
                &[(filter.as_str(), value), ("include_deleted", deleted)],
                None,
                None,
            )
            .await?;
        let machines: Vec<Machine> = Self::decode(&text)?;
        Ok(machines
            .into_iter()
            .filter(|machine| machine.config.metadata.get(key).map(String::as_str) == Some(value))
            .collect())
    }

    pub async fn create(&self, body: Value) -> Result<Machine, CallError> {
        let text = self
            .call(Method::POST, self.url(""), &[], Some(body), None)
            .await?;
        Self::decode(&text)
    }

    pub async fn start(&self, id: &str) -> Result<(), CallError> {
        let url = self.url(&format!("/{}/start", path_part(id)?));
        self.call(Method::POST, url, &[], None, None)
            .await
            .map(drop)
    }

    pub async fn stop(&self, id: &str) -> Result<(), CallError> {
        let url = self.url(&format!("/{}/stop", path_part(id)?));
        self.call(Method::POST, url, &[], None, None)
            .await
            .map(drop)
    }

    pub async fn destroy(&self, id: &str) -> Result<(), CallError> {
        let url = self.url(&format!("/{}", path_part(id)?));
        self.call(Method::DELETE, url, &[("force", "true")], None, None)
            .await
            .map(drop)
    }

    pub async fn exec(
        &self,
        id: &str,
        command: &[String],
        timeout: Duration,
    ) -> Result<ExecAnswer, CallError> {
        let url = self.url(&format!("/{}/exec", path_part(id)?));
        let body = serde_json::to_value(ExecRequest {
            command,
            timeout: timeout.as_secs().max(1),
        })
        .map_err(|error| CallError::NotSent(error.to_string()))?;
        let text = self
            .call(
                Method::POST,
                url,
                &[],
                Some(body),
                Some(timeout + self.call_timeout),
            )
            .await?;
        Self::decode(&text)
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

pub fn name_taken(status: u16) -> bool {
    status == StatusCode::CONFLICT.as_u16() || status == StatusCode::UNPROCESSABLE_ENTITY.as_u16()
}
