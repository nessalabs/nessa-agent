use nessa_browser_sessions::served_origin::{BearerOrigin, ServedOrigin};
use axum::extract::{Request, State};
use axum::http::{header, HeaderMap, HeaderValue, StatusCode};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};

pub const HEALTH: &str = "/health";

pub async fn pin_host(
    State(served): State<ServedOrigin>,
    request: Request,
    next: Next,
) -> Response {
    if request.uri().path() == HEALTH || served.admits_host(request.headers()) {
        return next.run(request).await;
    }
    StatusCode::MISDIRECTED_REQUEST.into_response()
}

/// How long a browser may remember a ticket route's preflight answer, in
/// seconds.
const PREFLIGHT_MAX_AGE: &str = "600";

/// Every answer varies by origin, a refusal of an origin included, so no cache
/// hands one origin's answer to another. A trusted page is told it may read it.
pub fn with_cors(mut response: Response, allowed: BearerOrigin) -> Response {
    let headers = response.headers_mut();
    headers.insert(header::VARY, HeaderValue::from_static("origin"));
    if let BearerOrigin::Cross(origin) = allowed {
        headers.insert(header::ACCESS_CONTROL_ALLOW_ORIGIN, origin);
    }
    response
}

/// A ticket route's `OPTIONS`: a browser asks before it sends a request
/// carrying a header of its own from another origin, which is every request
/// from the desktop shell and from the development server. `methods` and
/// `request_headers` are what the route lets such a page send.
pub fn preflight(
    served: &ServedOrigin,
    headers: &HeaderMap,
    methods: &'static str,
    request_headers: &'static str,
) -> Response {
    let allowed = served.bearer(headers);
    if matches!(allowed, BearerOrigin::Refused) {
        return with_cors(StatusCode::FORBIDDEN.into_response(), allowed);
    }
    let mut response = StatusCode::NO_CONTENT.into_response();
    let answer = response.headers_mut();
    answer.insert(
        header::ACCESS_CONTROL_ALLOW_METHODS,
        HeaderValue::from_static(methods),
    );
    answer.insert(
        header::ACCESS_CONTROL_ALLOW_HEADERS,
        HeaderValue::from_static(request_headers),
    );
    answer.insert(
        header::ACCESS_CONTROL_MAX_AGE,
        HeaderValue::from_static(PREFLIGHT_MAX_AGE),
    );
    with_cors(response, allowed)
}
