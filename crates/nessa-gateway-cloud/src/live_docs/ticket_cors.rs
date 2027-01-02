use axum::{
    http::{header, HeaderMap, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
};
use nessa_browser_sessions::served_origin::{BearerOrigin, ServedOrigin};

const PREFLIGHT_MAX_AGE: &str = "600";
const TICKET_METHODS: &str = "POST, OPTIONS";
const TICKET_HEADERS: &str = "authorization, content-type";

pub(super) fn with_cors(mut response: Response, allowed: BearerOrigin) -> Response {
    let headers = response.headers_mut();
    headers.insert(header::VARY, HeaderValue::from_static("origin"));
    if let BearerOrigin::Cross(origin) = allowed {
        headers.insert(header::ACCESS_CONTROL_ALLOW_ORIGIN, origin);
        headers.insert(
            header::ACCESS_CONTROL_ALLOW_CREDENTIALS,
            HeaderValue::from_static("true"),
        );
    }
    response
}

pub(super) fn preflight(served: &ServedOrigin, headers: &HeaderMap) -> Response {
    let allowed = served.bearer(headers);
    if matches!(allowed, BearerOrigin::Refused) {
        return with_cors(StatusCode::FORBIDDEN.into_response(), allowed);
    }
    let mut response = StatusCode::NO_CONTENT.into_response();
    let answer = response.headers_mut();
    answer.insert(
        header::ACCESS_CONTROL_ALLOW_METHODS,
        HeaderValue::from_static(TICKET_METHODS),
    );
    answer.insert(
        header::ACCESS_CONTROL_ALLOW_HEADERS,
        HeaderValue::from_static(TICKET_HEADERS),
    );
    answer.insert(
        header::ACCESS_CONTROL_MAX_AGE,
        HeaderValue::from_static(PREFLIGHT_MAX_AGE),
    );
    with_cors(response, allowed)
}

pub(super) fn status_for_access(error: nessa_auth::application::ports::AccessError) -> StatusCode {
    use nessa_auth::application::ports::AccessError;
    match error {
        AccessError::InvalidCredential
        | AccessError::CredentialExpired
        | AccessError::IdentityMismatch => StatusCode::UNAUTHORIZED,
        AccessError::Denied
        | AccessError::CredentialRevoked
        | AccessError::InactiveMembership
        | AccessError::StaleRevision => StatusCode::FORBIDDEN,
        AccessError::Unavailable => StatusCode::SERVICE_UNAVAILABLE,
    }
}

pub(super) fn status_for_library(refusal: nessa_product_values::SharedRefusal) -> StatusCode {
    use nessa_product_values::SharedRefusal;
    match refusal {
        SharedRefusal::NotSignedIn => StatusCode::UNAUTHORIZED,
        SharedRefusal::NotAllowed => StatusCode::FORBIDDEN,
        _ => StatusCode::SERVICE_UNAVAILABLE,
    }
}
