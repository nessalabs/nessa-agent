use std::time::Duration;

use async_trait::async_trait;
use serde_json::Value;

use super::super::domain::{
    AccessToken, GithubAccount, GithubReadKind, GithubRepository, GithubUserRead, GithubWriteKind,
};

#[derive(Clone, PartialEq, Eq)]
pub struct DeviceCode(pub String);

impl std::fmt::Debug for DeviceCode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("DeviceCode(..)")
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeviceAuthorization {
    pub device_code: DeviceCode,
    pub user_code: String,
    pub verification_uri: String,
    pub expires_in: Duration,
    pub interval: Duration,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PollAnswer {
    Pending,
    SlowDown {
        interval: Duration,
    },
    Granted(AccessToken),
    GrantedWithRefresh {
        token: AccessToken,
        refresh_token: AccessToken,
    },
    Expired,
    Denied,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ApiFailure {
    Unreachable,
    Rejected,
    Unauthorized,
    Malformed,
    TooLarge,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GithubWriteRefusal {
    NotAllowed,
    Conflict,
    Invalid,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GithubReadFailure {
    NotFound,
    Unauthorized,
    Forbidden,
    Unreachable,
    RateLimited,
    Moved,
    TooLarge,
    InvalidAnswer,
    NotWritten(GithubWriteRefusal),
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GithubAnswerMeta {
    pub date: Option<i64>,
    pub etag: Option<String>,
    pub remaining: Option<u64>,
    pub reset: Option<i64>,
    pub retry_after: Option<u64>,
    pub created: bool,
    pub location: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum GithubBody {
    Fresh { value: Value, bytes: usize },
    NotModified,
}

#[derive(Clone, Debug, PartialEq)]
pub struct GithubResponse {
    pub meta: GithubAnswerMeta,
    pub body: Result<GithubBody, GithubReadFailure>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RefreshedTokens {
    pub token: AccessToken,
    pub refresh_token: Option<AccessToken>,
}

#[async_trait]
pub trait GithubApi: Send + Sync {
    async fn request_device_code(&self) -> Result<DeviceAuthorization, ApiFailure>;
    async fn poll(&self, device_code: &DeviceCode) -> Result<PollAnswer, ApiFailure>;
    async fn refresh_token(
        &self,
        _refresh_token: &AccessToken,
    ) -> Result<RefreshedTokens, ApiFailure> {
        Err(ApiFailure::Unauthorized)
    }
    async fn account(&self, token: &AccessToken) -> Result<GithubAccount, ApiFailure>;
    async fn read_repository(
        &self,
        token: &AccessToken,
        repository: &GithubRepository,
        kind: GithubReadKind,
        etag: Option<&str>,
    ) -> GithubResponse;
    async fn read_user(&self, _token: &AccessToken, _read: GithubUserRead) -> GithubResponse {
        GithubResponse {
            meta: GithubAnswerMeta::default(),
            body: Err(GithubReadFailure::InvalidAnswer),
        }
    }
    async fn write_repository(
        &self,
        _token: &AccessToken,
        _repository: &GithubRepository,
        _kind: GithubWriteKind,
        _payload: Value,
    ) -> GithubResponse {
        GithubResponse {
            meta: GithubAnswerMeta::default(),
            body: Err(GithubReadFailure::InvalidAnswer),
        }
    }
    async fn graphql(
        &self,
        _token: &AccessToken,
        _document: &'static str,
        _variables: Value,
    ) -> GithubResponse {
        GithubResponse {
            meta: GithubAnswerMeta::default(),
            body: Err(GithubReadFailure::InvalidAnswer),
        }
    }
}
