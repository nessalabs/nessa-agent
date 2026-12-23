//! The device flow and the account read, over HTTPS to GitHub (or HTTP to a
//! fake on this machine, which [`GithubApp`] alone admits).
//!
//! What GitHub's answers mean is decided by the pure functions below
//! ([`device_authorization`], [`poll_answer`], [`account`]), each tested on
//! GitHub's documented shapes; the client only carries bytes. A redirect is
//! a status, never followed.
use std::time::Duration;

use async_trait::async_trait;
use serde_json::Value;

use nessa_github::application::GithubApp;
use nessa_github::application::{
    ApiFailure, DeviceAuthorization, DeviceCode, GithubAnswerMeta, GithubApi, GithubBody,
    GithubReadFailure, GithubResponse, PollAnswer, RefreshedTokens,
};
use nessa_github::domain::{
    AccessToken, GithubAccount, GithubReadKind, GithubRepository, GithubUserRead, GithubWriteKind,
};
use nessa_https_archives::infrastructure::https_archives::install_tls_backend;

/// Shorter than [`CALL_TIMEOUT`], so a connect that never completes fails
/// as itself.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
const CALL_TIMEOUT: Duration = Duration::from_secs(30);
/// Every answer here is a few hundred bytes; a larger one is not GitHub's.
const BODY_LIMIT: usize = 65_536;
/// GitHub's own default when an answer names no interval.
const DEFAULT_INTERVAL: Duration = Duration::from_secs(5);
/// The fastest the gateway polls, whatever an answer asks.
const MIN_INTERVAL: Duration = Duration::from_secs(1);
/// What GitHub adds to the interval on `slow_down` when it names none.
const SLOW_DOWN_STEP: Duration = Duration::from_secs(5);
/// The longest values the wire carries (`GithubCode`, `GithubAccount` in
/// `protocol/product/v1.json`); a longer one is not an answer this reads.
const MAX_USER_CODE_BYTES: usize = 64;
const MAX_URI_BYTES: usize = 2048;
const MAX_LOGIN_BYTES: usize = 256;
/// Never shown; bounded so the poll's form stays small.
const MAX_DEVICE_CODE_BYTES: usize = 1024;
const MAX_ETAG_BYTES: usize = 256;
const GRAPHQL_ANSWER_LIMIT: usize = 4 * 1024 * 1024;
const DEVICE_GRANT: &str = "urn:ietf:params:oauth:grant-type:device_code";

pub struct GithubHttps {
    pub(super) app: GithubApp,
    pub(super) client: reqwest::Client,
}

impl GithubHttps {
    /// `None` when no HTTP client can be built on this machine.
    pub fn new(app: GithubApp) -> Option<Self> {
        install_tls_backend();
        reqwest::Client::builder()
            .connect_timeout(CONNECT_TIMEOUT)
            .timeout(CALL_TIMEOUT)
            .redirect(reqwest::redirect::Policy::none())
            .user_agent("Nessa")
            .build()
            .ok()
            .map(|client| Self { app, client })
    }

    pub async fn read_unique_repository(
        &self,
        token: &AccessToken,
        repository: &GithubRepository,
        kind: GithubReadKind,
    ) -> GithubResponse {
        self.repository_get(token, repository, kind, ReadMode::Unique)
            .await
    }

    async fn repository_get(
        &self,
        token: &AccessToken,
        repository: &GithubRepository,
        kind: GithubReadKind,
        mode: ReadMode<'_>,
    ) -> GithubResponse {
        let Ok(path) = repository.path(kind) else {
            return GithubResponse {
                meta: GithubAnswerMeta::default(),
                body: Err(GithubReadFailure::InvalidAnswer),
            };
        };
        let url = self.app.at(&self.app.api_url, &path);
        let mut request = self
            .client
            .get(url)
            .header(reqwest::header::ACCEPT, "application/vnd.github+json")
            .header("X-GitHub-Api-Version", "2022-11-28")
            .bearer_auth(token.expose());
        if let ReadMode::Conditional(etag) = mode {
            request = request.header(reqwest::header::IF_NONE_MATCH, etag);
        }
        let sent = self.send_within(request, kind.answer_limit()).await;
        read_response(sent, mode)
    }

    async fn post_form(&self, url: String, fields: &[(&str, &str)]) -> Result<Answer, ApiFailure> {
        let body = url::form_urlencoded::Serializer::new(String::new())
            .extend_pairs(fields)
            .finish();
        let request = self
            .client
            .post(url)
            .header(reqwest::header::ACCEPT, "application/json")
            .header(
                reqwest::header::CONTENT_TYPE,
                "application/x-www-form-urlencoded",
            )
            .body(body);
        self.send(request).await
    }

    async fn send(&self, request: reqwest::RequestBuilder) -> Result<Answer, ApiFailure> {
        self.send_within(request, BODY_LIMIT)
            .await
            .map_err(|failed| failed.failure)
    }

    pub(super) async fn send_within(
        &self,
        request: reqwest::RequestBuilder,
        limit: usize,
    ) -> Result<Answer, Failed> {
        let mut response = request.send().await.map_err(|_| Failed {
            failure: ApiFailure::Unreachable,
            meta: Box::default(),
        })?;
        let status = response.status().as_u16();
        let headers = response.headers();
        let rate_limited = headers
            .get("x-ratelimit-remaining")
            .is_some_and(|value| value.as_bytes() == b"0")
            || headers.contains_key(reqwest::header::RETRY_AFTER);
        let meta = meta(headers);
        let failed = |failure| Failed {
            failure,
            meta: Box::new(meta.clone()),
        };
        let mut body = Vec::new();
        while let Some(chunk) = response
            .chunk()
            .await
            .map_err(|_| failed(ApiFailure::Unreachable))?
        {
            if body.len().saturating_add(chunk.len()) > limit {
                return Err(failed(ApiFailure::TooLarge));
            }
            body.extend_from_slice(&chunk);
        }
        Ok(Answer {
            status,
            rate_limited,
            body,
            meta,
        })
    }
}

const MAX_LOCATION_BYTES: usize = 2048;

fn meta(headers: &reqwest::header::HeaderMap) -> GithubAnswerMeta {
    let text = |name: &str| headers.get(name).and_then(|value| value.to_str().ok());
    let number = |name: &str| text(name).and_then(|value| value.trim().parse::<u64>().ok());
    GithubAnswerMeta {
        date: text("date")
            .and_then(|value| httpdate::parse_http_date(value).ok())
            .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
            .and_then(|since| i64::try_from(since.as_secs()).ok()),
        etag: text("etag")
            .filter(|value| !value.is_empty() && value.len() <= MAX_ETAG_BYTES)
            .map(str::to_owned),
        remaining: number("x-ratelimit-remaining"),
        reset: number("x-ratelimit-reset").and_then(|reset| i64::try_from(reset).ok()),
        retry_after: number("retry-after"),
        created: false,
        location: text("location")
            .filter(|value| !value.is_empty() && value.len() <= MAX_LOCATION_BYTES)
            .map(str::to_owned),
    }
}

/// One HTTP answer, before it means anything.
pub(super) struct Failed {
    failure: ApiFailure,
    meta: Box<GithubAnswerMeta>,
}

pub(super) struct Answer {
    pub(super) status: u16,
    /// GitHub said its rate limit was reached: no requests left, or wait
    /// before the next.
    pub(super) rate_limited: bool,
    pub(super) body: Vec<u8>,
    pub(super) meta: GithubAnswerMeta,
}

#[async_trait]
impl GithubApi for GithubHttps {
    async fn request_device_code(&self) -> Result<DeviceAuthorization, ApiFailure> {
        let url = self.app.at(&self.app.web_url, "login/device/code");
        let answer = self
            .post_form(url, &[("client_id", &self.app.client_id)])
            .await?;
        device_authorization(&answer)
    }

    async fn poll(&self, device_code: &DeviceCode) -> Result<PollAnswer, ApiFailure> {
        let url = self.app.at(&self.app.web_url, "login/oauth/access_token");
        let answer = self
            .post_form(
                url,
                &[
                    ("client_id", &self.app.client_id),
                    ("device_code", &device_code.0),
                    ("grant_type", DEVICE_GRANT),
                ],
            )
            .await?;
        poll_answer(&answer)
    }

    async fn refresh_token(
        &self,
        refresh_token: &AccessToken,
    ) -> Result<RefreshedTokens, ApiFailure> {
        let url = self.app.at(&self.app.web_url, "login/oauth/access_token");
        let answer = self
            .post_form(
                url,
                &[
                    ("client_id", &self.app.client_id),
                    ("grant_type", "refresh_token"),
                    ("refresh_token", refresh_token.expose()),
                ],
            )
            .await?;
        refresh_answer(&answer)
    }

    async fn account(&self, token: &AccessToken) -> Result<GithubAccount, ApiFailure> {
        let url = self.app.at(&self.app.api_url, "user");
        let request = self
            .client
            .get(url)
            .header(reqwest::header::ACCEPT, "application/vnd.github+json")
            .header("X-GitHub-Api-Version", "2022-11-28")
            .bearer_auth(token.expose());
        account(&self.send(request).await?)
    }

    async fn read_repository(
        &self,
        token: &AccessToken,
        repository: &GithubRepository,
        kind: GithubReadKind,
        etag: Option<&str>,
    ) -> GithubResponse {
        self.repository_get(
            token,
            repository,
            kind,
            etag.map_or(ReadMode::Standard, ReadMode::Conditional),
        )
        .await
    }

    async fn read_user(&self, token: &AccessToken, read: GithubUserRead) -> GithubResponse {
        let url = self.app.at(&self.app.api_url, &read.path());
        let request = self
            .client
            .get(url)
            .header(reqwest::header::ACCEPT, "application/vnd.github+json")
            .header("X-GitHub-Api-Version", "2022-11-28")
            .bearer_auth(token.expose());
        read_response(
            self.send_within(request, GithubUserRead::ANSWER_LIMIT)
                .await,
            ReadMode::Standard,
        )
    }

    async fn write_repository(
        &self,
        token: &AccessToken,
        repository: &GithubRepository,
        kind: GithubWriteKind,
        payload: Value,
    ) -> GithubResponse {
        let Ok(path) = repository.write_path(kind) else {
            return GithubResponse {
                meta: GithubAnswerMeta::default(),
                body: Err(GithubReadFailure::InvalidAnswer),
            };
        };
        let url = self.app.at(&self.app.api_url, &path);
        let base = match kind {
            GithubWriteKind::DeleteCommentReaction { .. } => self.client.delete(url),
            GithubWriteKind::IssueComment { .. } | GithubWriteKind::CommentReaction { .. } => {
                self.client.post(url).json(&payload)
            }
        };
        let request = base
            .header(reqwest::header::ACCEPT, "application/vnd.github+json")
            .header("X-GitHub-Api-Version", "2022-11-28")
            .bearer_auth(token.expose());
        write_response(self.send_within(request, 256 * 1024).await)
    }

    async fn graphql(
        &self,
        token: &AccessToken,
        document: &'static str,
        variables: Value,
    ) -> GithubResponse {
        let url = self.app.at(&self.app.api_url, "graphql");
        let request = self
            .client
            .post(url)
            .header(reqwest::header::ACCEPT, "application/json")
            .bearer_auth(token.expose())
            .json(&serde_json::json!({ "query": document, "variables": variables }));
        read_response(
            self.send_within(request, GRAPHQL_ANSWER_LIMIT).await,
            ReadMode::Standard,
        )
    }
}

fn write_response(sent: Result<Answer, Failed>) -> GithubResponse {
    match sent {
        Ok(answer) => {
            let mut meta = answer.meta.clone();
            meta.created = answer.status == 201;
            GithubResponse {
                body: write_answer(&answer).map(|value| GithubBody::Fresh {
                    value,
                    bytes: answer.body.len(),
                }),
                meta,
            }
        }
        Err(Failed { failure, meta }) => GithubResponse {
            meta: *meta,
            body: Err(match failure {
                ApiFailure::Unreachable => GithubReadFailure::Unreachable,
                ApiFailure::TooLarge => GithubReadFailure::TooLarge,
                ApiFailure::Malformed => GithubReadFailure::InvalidAnswer,
                ApiFailure::Rejected | ApiFailure::Unauthorized => GithubReadFailure::Unauthorized,
            }),
        },
    }
}

#[derive(Clone, Copy)]
enum ReadMode<'a> {
    Standard,
    Conditional(&'a str),
    Unique,
}

fn read_response(sent: Result<Answer, Failed>, mode: ReadMode<'_>) -> GithubResponse {
    match sent {
        Ok(answer) => GithubResponse {
            body: conditional_answer(&answer, mode),
            meta: answer.meta,
        },
        Err(Failed { failure, meta }) => GithubResponse {
            meta: *meta,
            body: Err(match failure {
                ApiFailure::Unreachable => GithubReadFailure::Unreachable,
                ApiFailure::TooLarge => GithubReadFailure::TooLarge,
                ApiFailure::Malformed => GithubReadFailure::InvalidAnswer,
                ApiFailure::Rejected | ApiFailure::Unauthorized => GithubReadFailure::Unauthorized,
            }),
        },
    }
}

fn conditional_answer(
    answer: &Answer,
    mode: ReadMode<'_>,
) -> Result<GithubBody, GithubReadFailure> {
    if answer.status == 304 && matches!(mode, ReadMode::Conditional(_)) {
        return Ok(GithubBody::NotModified);
    }
    repository_answer(answer, mode).map(|value| GithubBody::Fresh {
        value,
        bytes: answer.body.len(),
    })
}

/// What a repository read's answer means. A 403 is a rate limit when
/// GitHub says so in its headers or names a rate limit in its message
/// (the secondary limit), and a refused sign-in otherwise.
fn repository_answer(answer: &Answer, mode: ReadMode<'_>) -> Result<Value, GithubReadFailure> {
    match answer.status {
        200 => match mode {
            ReadMode::Unique => std::str::from_utf8(&answer.body)
                .ok()
                .and_then(|text| nessa_protocol::protocol::unique_value(text).ok())
                .ok_or(GithubReadFailure::InvalidAnswer),
            ReadMode::Standard | ReadMode::Conditional(_) => {
                serde_json::from_slice(&answer.body).map_err(|_| GithubReadFailure::InvalidAnswer)
            }
        },
        403 if answer.rate_limited || names_rate_limit(&answer.body) => {
            Err(GithubReadFailure::RateLimited)
        }
        429 => Err(GithubReadFailure::RateLimited),
        401 => Err(GithubReadFailure::Unauthorized),
        403 => Err(GithubReadFailure::Forbidden),
        404 | 410 => Err(GithubReadFailure::NotFound),
        301 | 302 | 307 | 308 => Err(GithubReadFailure::Moved),
        500..=599 => Err(GithubReadFailure::Unreachable),
        _ => Err(GithubReadFailure::InvalidAnswer),
    }
}

fn write_answer(answer: &Answer) -> Result<Value, GithubReadFailure> {
    match answer.status {
        200 | 201 => {
            serde_json::from_slice(&answer.body).map_err(|_| GithubReadFailure::InvalidAnswer)
        }
        204 => Ok(Value::Null),
        _ => repository_answer(answer, ReadMode::Standard),
    }
}

fn names_rate_limit(body: &[u8]) -> bool {
    serde_json::from_slice::<Value>(body)
        .ok()
        .and_then(|body| body.get("message")?.as_str().map(str::to_ascii_lowercase))
        .is_some_and(|message| message.contains("rate limit"))
}

/// A server failure or a rate limit (403 and 429, as GitHub sends them) is no
/// answer yet; any other refusal is GitHub's refusal of the app.
fn refused(status: u16) -> ApiFailure {
    if status >= 500 || status == 403 || status == 429 {
        ApiFailure::Unreachable
    } else {
        ApiFailure::Rejected
    }
}

fn json(answer: &Answer) -> Result<Value, ApiFailure> {
    serde_json::from_slice(&answer.body).map_err(|_| ApiFailure::Malformed)
}

fn seconds(value: &Value) -> Option<Duration> {
    value.as_u64().map(Duration::from_secs)
}

pub(super) fn device_authorization(answer: &Answer) -> Result<DeviceAuthorization, ApiFailure> {
    if answer.status != 200 {
        return Err(refused(answer.status));
    }
    let body = json(answer)?;
    if body.get("error").is_some() {
        return Err(ApiFailure::Rejected);
    }
    let text = |key: &str, limit: usize| {
        body.get(key)
            .and_then(Value::as_str)
            .filter(|value| !value.is_empty() && value.len() <= limit)
            .map(str::to_owned)
            .ok_or(ApiFailure::Malformed)
    };
    let verification_uri = text("verification_uri", MAX_URI_BYTES)?;
    if !verification_uri.starts_with("https://") && !verification_uri.starts_with("http://") {
        return Err(ApiFailure::Malformed);
    }
    Ok(DeviceAuthorization {
        device_code: DeviceCode(text("device_code", MAX_DEVICE_CODE_BYTES)?),
        user_code: text("user_code", MAX_USER_CODE_BYTES)?,
        verification_uri,
        expires_in: body
            .get("expires_in")
            .and_then(seconds)
            .ok_or(ApiFailure::Malformed)?,
        interval: body
            .get("interval")
            .and_then(seconds)
            .unwrap_or(DEFAULT_INTERVAL)
            .max(MIN_INTERVAL),
    })
}

pub(super) fn poll_answer(answer: &Answer) -> Result<PollAnswer, ApiFailure> {
    if answer.status != 200 {
        return Err(refused(answer.status));
    }
    let body = json(answer)?;
    if let Some(token) = body.get("access_token").and_then(Value::as_str) {
        let access = AccessToken::new(token.to_owned()).ok_or(ApiFailure::Malformed)?;
        if let Some(raw_refresh) = body.get("refresh_token").filter(|value| !value.is_null()) {
            let raw = raw_refresh.as_str().ok_or(ApiFailure::Malformed)?;
            let refresh = AccessToken::new(raw.to_owned()).ok_or(ApiFailure::Malformed)?;
            return Ok(PollAnswer::GrantedWithRefresh {
                token: access,
                refresh_token: refresh,
            });
        }
        return Ok(PollAnswer::Granted(access));
    }
    match body.get("error").and_then(Value::as_str) {
        Some("authorization_pending") => Ok(PollAnswer::Pending),
        Some("slow_down") => Ok(PollAnswer::SlowDown {
            interval: body
                .get("interval")
                .and_then(seconds)
                .unwrap_or(DEFAULT_INTERVAL + SLOW_DOWN_STEP),
        }),
        Some("expired_token") => Ok(PollAnswer::Expired),
        Some("access_denied") => Ok(PollAnswer::Denied),
        Some(_) => Err(ApiFailure::Rejected),
        None => Err(ApiFailure::Malformed),
    }
}

pub(super) fn refresh_answer(answer: &Answer) -> Result<RefreshedTokens, ApiFailure> {
    if answer.status != 200 {
        return Err(refused(answer.status));
    }
    let body = json(answer)?;
    if let Some(token) = body.get("access_token").and_then(Value::as_str) {
        let access = AccessToken::new(token.to_owned()).ok_or(ApiFailure::Malformed)?;
        let refresh_token = match body.get("refresh_token").filter(|value| !value.is_null()) {
            Some(raw_refresh) => {
                let raw = raw_refresh.as_str().ok_or(ApiFailure::Malformed)?;
                Some(AccessToken::new(raw.to_owned()).ok_or(ApiFailure::Malformed)?)
            }
            None => None,
        };
        return Ok(RefreshedTokens {
            token: access,
            refresh_token,
        });
    }
    match body.get("error").and_then(Value::as_str) {
        Some("server_error" | "temporarily_unavailable" | "slow_down") => {
            Err(ApiFailure::Unreachable)
        }
        Some("bad_refresh_token" | "invalid_grant" | "unauthorized_client") => {
            Err(ApiFailure::Unauthorized)
        }
        Some(_) => Err(ApiFailure::Rejected),
        None => Err(ApiFailure::Malformed),
    }
}

pub(super) fn account(answer: &Answer) -> Result<GithubAccount, ApiFailure> {
    match answer.status {
        200 => {}
        401 => return Err(ApiFailure::Unauthorized),
        status => return Err(refused(status)),
    }
    let body = json(answer)?;
    Ok(GithubAccount {
        id: body
            .get("id")
            .and_then(Value::as_u64)
            .ok_or(ApiFailure::Malformed)?,
        login: body
            .get("login")
            .and_then(Value::as_str)
            .filter(|login| !login.is_empty() && login.len() <= MAX_LOGIN_BYTES)
            .ok_or(ApiFailure::Malformed)?
            .to_owned(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn answer(status: u16, body: Value) -> Answer {
        Answer {
            status,
            rate_limited: false,
            body: serde_json::to_vec(&body).unwrap(),
            meta: GithubAnswerMeta::default(),
        }
    }

    #[test]
    fn a_device_code_answer_is_read_as_github_documents_it() {
        let read = device_authorization(&answer(
            200,
            json!({"device_code": "dc", "user_code": "ABCD-1234",
                   "verification_uri": "https://github.com/login/device",
                   "expires_in": 899, "interval": 5}),
        ))
        .unwrap();
        assert_eq!(read.device_code, DeviceCode("dc".into()));
        assert_eq!(read.user_code, "ABCD-1234");
        assert_eq!(read.expires_in, Duration::from_secs(899));
        assert_eq!(read.interval, Duration::from_secs(5));
        let eager = device_authorization(&answer(
            200,
            json!({"device_code": "dc", "user_code": "ABCD-1234",
                   "verification_uri": "https://github.com/login/device",
                   "expires_in": 899, "interval": 0}),
        ))
        .unwrap();
        assert_eq!(eager.interval, MIN_INTERVAL, "never a busy loop");
        // The device flow switched off for the app is a refusal of the app.
        assert_eq!(
            device_authorization(&answer(400, json!({"error": "device_flow_disabled"}))),
            Err(ApiFailure::Rejected)
        );
        assert_eq!(
            device_authorization(&answer(200, json!({"error": "unauthorized_client"}))),
            Err(ApiFailure::Rejected)
        );
        assert_eq!(
            device_authorization(&answer(503, json!({}))),
            Err(ApiFailure::Unreachable)
        );
        assert_eq!(
            device_authorization(&answer(200, json!({"user_code": "x"}))),
            Err(ApiFailure::Malformed)
        );
    }

    #[test]
    fn each_poll_answer_means_what_github_says() {
        let read = |body| poll_answer(&answer(200, body));
        assert_eq!(
            read(json!({"error": "authorization_pending"})),
            Ok(PollAnswer::Pending)
        );
        assert_eq!(
            read(json!({"error": "slow_down", "interval": 10})),
            Ok(PollAnswer::SlowDown {
                interval: Duration::from_secs(10)
            })
        );
        assert_eq!(
            read(json!({"error": "slow_down"})),
            Ok(PollAnswer::SlowDown {
                interval: Duration::from_secs(10)
            })
        );
        assert_eq!(
            read(json!({"error": "expired_token"})),
            Ok(PollAnswer::Expired)
        );
        assert_eq!(
            read(json!({"error": "access_denied"})),
            Ok(PollAnswer::Denied)
        );
        assert_eq!(
            read(json!({"error": "incorrect_client_credentials"})),
            Err(ApiFailure::Rejected)
        );
        assert_eq!(
            read(json!({"access_token": "ghu_x", "token_type": "bearer"})),
            Ok(PollAnswer::Granted(
                AccessToken::new("ghu_x".into()).unwrap()
            ))
        );
        assert_eq!(
            read(json!({"access_token": ""})),
            Err(ApiFailure::Malformed)
        );
        assert_eq!(read(json!({})), Err(ApiFailure::Malformed));
    }

    #[test]
    fn the_account_is_its_id_and_login_and_a_refused_token_says_so() {
        assert_eq!(
            account(&answer(200, json!({"id": 7, "login": "octo"}))),
            Ok(GithubAccount {
                id: 7,
                login: "octo".into()
            })
        );
        assert_eq!(
            account(&answer(401, json!({}))),
            Err(ApiFailure::Unauthorized)
        );
        assert_eq!(
            account(&answer(502, json!({}))),
            Err(ApiFailure::Unreachable)
        );
        assert_eq!(
            account(&answer(200, json!({"login": "octo"}))),
            Err(ApiFailure::Malformed)
        );
        // A rate limit is no answer yet, never a refused token.
        for status in [403, 429] {
            assert_eq!(
                account(&answer(status, json!({}))),
                Err(ApiFailure::Unreachable)
            );
            assert_eq!(
                poll_answer(&answer(status, json!({}))),
                Err(ApiFailure::Unreachable)
            );
        }
        // Longer than the wire carries is not an answer.
        assert_eq!(
            account(&answer(200, json!({"id": 7, "login": "o".repeat(257)}))),
            Err(ApiFailure::Malformed)
        );
        assert_eq!(
            device_authorization(&answer(
                200,
                json!({"device_code": "dc", "user_code": "A".repeat(65),
                       "verification_uri": "https://github.com/login/device",
                       "expires_in": 899}),
            )),
            Err(ApiFailure::Malformed)
        );
    }

    #[test]
    fn provider_reads_require_unique_keys_and_share_repository_statuses() {
        let duplicate = || Answer {
            body: br#"{"private":true,"private":false}"#.to_vec(),
            ..answer(200, json!({}))
        };
        assert_eq!(
            read_response(Ok(duplicate()), ReadMode::Unique).body,
            Err(GithubReadFailure::InvalidAnswer)
        );
        assert!(
            matches!(read_response(Ok(duplicate()), ReadMode::Standard).body, Ok(GithubBody::Fresh { value, .. }) if value == json!({"private":false}))
        );
        for status in [200, 304, 403, 404, 429, 500] {
            let read = |mode| read_response(Ok(answer(status, json!({"id":7}))), mode).body;
            assert_eq!(read(ReadMode::Unique), read(ReadMode::Standard));
        }
    }

    #[test]
    fn repository_reads_refuse_redirects_errors_and_malformed_answers() {
        let standard = |a: &Answer| repository_answer(a, ReadMode::Standard);
        assert_eq!(standard(&answer(200, json!({"id":7}))), Ok(json!({"id":7})));
        for (status, failure) in [
            (301, GithubReadFailure::Moved),
            (302, GithubReadFailure::Moved),
            (304, GithubReadFailure::InvalidAnswer),
            (401, GithubReadFailure::Unauthorized),
            (403, GithubReadFailure::Forbidden),
            (404, GithubReadFailure::NotFound),
            (410, GithubReadFailure::NotFound),
            (429, GithubReadFailure::RateLimited),
            (502, GithubReadFailure::Unreachable),
        ] {
            assert_eq!(standard(&answer(status, json!({}))), Err(failure));
        }
        assert_eq!(
            standard(&Answer {
                rate_limited: true,
                ..answer(403, json!({"message": "Forbidden"}))
            }),
            Err(GithubReadFailure::RateLimited)
        );
        assert_eq!(
            standard(&answer(
                403,
                json!({"message": "You have exceeded a secondary rate limit."})
            )),
            Err(GithubReadFailure::RateLimited)
        );
        assert_eq!(
            standard(&Answer {
                body: b"not JSON".to_vec(),
                ..answer(200, json!({}))
            }),
            Err(GithubReadFailure::InvalidAnswer)
        );
    }

    #[test]
    fn a_304_is_not_modified_only_when_an_etag_was_sent() {
        assert_eq!(
            conditional_answer(&answer(304, json!({})), ReadMode::Conditional("etag")),
            Ok(GithubBody::NotModified)
        );
        assert_eq!(
            conditional_answer(&answer(304, json!({})), ReadMode::Standard),
            Err(GithubReadFailure::InvalidAnswer)
        );
    }

    #[test]
    fn every_read_keeps_what_github_said_about_the_budget() {
        let spent = GithubAnswerMeta {
            remaining: Some(0),
            retry_after: Some(90),
            ..GithubAnswerMeta::default()
        };
        let response = read_response(
            Ok(Answer {
                meta: spent.clone(),
                ..answer(200, json!([]))
            }),
            ReadMode::Standard,
        );
        assert_eq!(response.meta, spent);
        let too_large = read_response(
            Err(Failed {
                failure: ApiFailure::TooLarge,
                meta: Box::new(spent.clone()),
            }),
            ReadMode::Standard,
        );
        assert_eq!(too_large.meta, spent);
        assert_eq!(too_large.body, Err(GithubReadFailure::TooLarge));
    }

    #[test]
    fn the_headers_a_read_keeps_are_read_as_github_sends_them() {
        let mut headers = reqwest::header::HeaderMap::new();
        headers.insert("date", "Wed, 02 Dec 2026 07:02:03 GMT".parse().unwrap());
        headers.insert("etag", "W/\"abc\"".parse().unwrap());
        headers.insert("x-ratelimit-remaining", "41".parse().unwrap());
        headers.insert("x-ratelimit-reset", "1796197323".parse().unwrap());
        headers.insert("retry-after", "not a number".parse().unwrap());
        let read = meta(&headers);
        assert_eq!(read.date, Some(1_796_194_923));
        assert_eq!(read.etag.as_deref(), Some("W/\"abc\""));
        assert_eq!(read.remaining, Some(41));
        assert_eq!(read.reset, Some(1_796_197_323));
        assert_eq!(read.retry_after, None);
        assert_eq!(
            meta(&reqwest::header::HeaderMap::new()),
            GithubAnswerMeta::default()
        );
    }

    #[test]
    fn poll_and_refresh_answers_parse_refresh_tokens() {
        let granted = poll_answer(&answer(
            200,
            json!({"access_token": "ghu_one", "refresh_token": "ghr_one"}),
        ));
        assert_eq!(
            granted,
            Ok(PollAnswer::GrantedWithRefresh {
                token: AccessToken::new("ghu_one".into()).unwrap(),
                refresh_token: AccessToken::new("ghr_one".into()).unwrap(),
            })
        );
        let refreshed = refresh_answer(&answer(
            200,
            json!({"access_token": "ghu_two", "refresh_token": "ghr_two"}),
        ));
        assert_eq!(
            refreshed,
            Ok(RefreshedTokens {
                token: AccessToken::new("ghu_two".into()).unwrap(),
                refresh_token: Some(AccessToken::new("ghr_two".into()).unwrap()),
            })
        );
        assert_eq!(
            refresh_answer(&answer(200, json!({"error": "bad_refresh_token"}))),
            Err(ApiFailure::Unauthorized)
        );
    }
}
