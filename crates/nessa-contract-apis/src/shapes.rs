#![allow(clippy::enum_variant_names)]
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ApiRequestErrorCode {
    #[serde(rename = "session_not_found")]
    SessionNotFound,
    #[serde(rename = "session_works_elsewhere")]
    SessionWorksElsewhere,
    #[serde(rename = "api_request_gone")]
    ApiRequestGone,
    #[serde(rename = "api_request_too_large")]
    ApiRequestTooLarge,
    #[serde(rename = "api_requests_not_answered")]
    ApiRequestsNotAnswered,
    #[serde(rename = "api_requests_busy")]
    ApiRequestsBusy,
}
impl ApiRequestErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::SessionNotFound => "session_not_found",
            Self::SessionWorksElsewhere => "session_works_elsewhere",
            Self::ApiRequestGone => "api_request_gone",
            Self::ApiRequestTooLarge => "api_request_too_large",
            Self::ApiRequestsNotAnswered => "api_requests_not_answered",
            Self::ApiRequestsBusy => "api_requests_busy",
        }
    }
}
impl nessa_product_values::ErrorCode for ApiRequestErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ApiRequest {
    pub id: String,
    pub file: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    pub method: String,
    pub address: String,
    pub mark: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ApiRequestsListParams {
    pub session_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ApiRequestsListResult {
    pub items: Vec<ApiRequest>,
    pub has_more: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ApiRequestsGetParams {
    pub session_id: String,
    pub id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ApiRequestsGetResult {
    pub method: String,
    pub address: String,
    pub headers: String,
    pub body: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub body_file: Option<String>,
    pub mark: String,
}
