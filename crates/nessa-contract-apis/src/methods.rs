#![allow(clippy::enum_variant_names)]
use nessa_product_values::{ErrorCode, Method, ProductLane, TimeLimit};

use crate::shapes;

pub mod names {
    pub const API_REQUESTS_LIST: &str = "apiRequests.list";
    pub const API_REQUESTS_GET: &str = "apiRequests.get";
    pub const ALL: &[&str] = &[API_REQUESTS_LIST, API_REQUESTS_GET];
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ApiRequestsListError {
    SessionNotFound,
    SessionWorksElsewhere,
    ApiRequestsNotAnswered,
    ApiRequestsBusy,
}
impl ErrorCode for ApiRequestsListError {
    fn code(&self) -> &'static str {
        match *self {
            Self::SessionNotFound => "session_not_found",
            Self::SessionWorksElsewhere => "session_works_elsewhere",
            Self::ApiRequestsNotAnswered => "api_requests_not_answered",
            Self::ApiRequestsBusy => "api_requests_busy",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ApiRequestsGetError {
    SessionNotFound,
    SessionWorksElsewhere,
    ApiRequestGone,
    ApiRequestTooLarge,
    ApiRequestsNotAnswered,
    ApiRequestsBusy,
}
impl ErrorCode for ApiRequestsGetError {
    fn code(&self) -> &'static str {
        match *self {
            Self::SessionNotFound => "session_not_found",
            Self::SessionWorksElsewhere => "session_works_elsewhere",
            Self::ApiRequestGone => "api_request_gone",
            Self::ApiRequestTooLarge => "api_request_too_large",
            Self::ApiRequestsNotAnswered => "api_requests_not_answered",
            Self::ApiRequestsBusy => "api_requests_busy",
        }
    }
}
pub struct ApiRequestsList;
impl Method for ApiRequestsList {
    const NAME: &'static str = names::API_REQUESTS_LIST;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("terminals.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ApiRequestsListParams;
    type Answer = shapes::ApiRequestsListResult;
    type Error = ApiRequestsListError;
}
pub struct ApiRequestsGet;
impl Method for ApiRequestsGet {
    const NAME: &'static str = names::API_REQUESTS_GET;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("terminals.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ApiRequestsGetParams;
    type Answer = shapes::ApiRequestsGetResult;
    type Error = ApiRequestsGetError;
}
