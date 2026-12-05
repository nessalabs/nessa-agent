//! The Fly Machines REST API (`https://api.machines.dev/v1`), only as far as
//! the provider needs it. Every call says whether the request may have taken
//! effect when it failed: a refused connect never reached Fly, while a timeout
//! or a cut connection after the request was sent may have.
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
    /// The request never reached Fly.
    NotSent(String),
    /// Sent, and the answer was lost: it may have taken effect.
    Lost(String),
    /// Fly answered with this status.
    Status(u16, String),
}

/// What the error body may show: Fly's `error` field, cut short.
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

/// A Fly id or app name goes into a path, so it may hold only the characters
/// Fly gives them.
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

    /// Machines whose metadata `key` is `value`; destroyed ones too with
    /// `include_deleted`.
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
            )
            .await?;
        let machines: Vec<Machine> = Self::decode(&text)?;
        // A filter Fly ignored must not widen the answer.
        Ok(machines
            .into_iter()
            .filter(|machine| machine.config.metadata.get(key).map(String::as_str) == Some(value))
            .collect())
    }

    pub async fn create(&self, body: Value) -> Result<Machine, CallError> {
        let text = self
            .call(Method::POST, self.url(""), &[], Some(body))
            .await?;
        Self::decode(&text)
    }

    pub async fn start(&self, id: &str) -> Result<(), CallError> {
        let url = self.url(&format!("/{}/start", path_part(id)?));
        self.call(Method::POST, url, &[], None).await.map(drop)
    }

    pub async fn stop(&self, id: &str) -> Result<(), CallError> {
        let url = self.url(&format!("/{}/stop", path_part(id)?));
        self.call(Method::POST, url, &[], None).await.map(drop)
    }

    pub async fn destroy(&self, id: &str) -> Result<(), CallError> {
        let url = self.url(&format!("/{}", path_part(id)?));
        self.call(Method::DELETE, url, &[("force", "true")], None)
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
        let text = self.call(Method::POST, url, &[], Some(body)).await?;
        Self::decode(&text)
    }
}

/// The kind of a transport failure, never its URL (a query may carry a
/// metadata value, and nothing here may carry a token).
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

/// Statuses on which a create should look the key up again: Fly refuses a
/// second machine with a name in use.
pub fn name_taken(status: u16) -> bool {
    status == StatusCode::CONFLICT.as_u16() || status == StatusCode::UNPROCESSABLE_ENTITY.as_u16()
}
