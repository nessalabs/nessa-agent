use crate::browser_session::entrypoint::loopback_host;
use crate::web_app::application::{Page, WebApp};
use axum::{
    extract::{Path, RawQuery, State},
    http::{header, HeaderMap, HeaderValue, StatusCode},
    response::{IntoResponse, Redirect, Response},
    routing::get,
    Router,
};
use std::sync::Arc;

/// The query that makes the served window use this gateway's browser
/// sign-in (`src/desktop/model/workspace-backend.ts`).
const WINDOW: &str = "/?gateway";

pub fn router(app: Arc<WebApp>) -> Router {
    Router::new()
        .route("/", get(window))
        .route("/{page}", get(named_page))
        .route("/assets/{name}", get(asset))
        .with_state(app)
}

async fn window(
    State(app): State<Arc<WebApp>>,
    RawQuery(query): RawQuery,
    headers: HeaderMap,
) -> Response {
    let Some(host) = loopback(&headers) else {
        return match named_loopback(&headers) {
            Some(port) => with_common(
                Redirect::to(&format!("http://127.0.0.1{port}{WINDOW}")).into_response(),
                "no-store",
            ),
            None => StatusCode::FORBIDDEN.into_response(),
        };
    };
    if query.as_deref() != Some("gateway") {
        return with_common(Redirect::to(WINDOW).into_response(), "no-store");
    }
    serve_page(app.window(), host)
}

/// Another page the build made, such as a published file's own window
/// (`output.html`), by its file name.
async fn named_page(
    State(app): State<Arc<WebApp>>,
    Path(name): Path<String>,
    headers: HeaderMap,
) -> Response {
    let Some(host) = loopback(&headers) else {
        return StatusCode::FORBIDDEN.into_response();
    };
    match app.page(&name) {
        Some(page) => serve_page(page, host),
        None => StatusCode::NOT_FOUND.into_response(),
    }
}

fn serve_page(page: &Page, host: &str) -> Response {
    let Ok(policy) = HeaderValue::from_str(&page.content_policy(host)) else {
        return StatusCode::FORBIDDEN.into_response();
    };
    let mut response = page.html().to_vec().into_response();
    let answer = response.headers_mut();
    answer.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/html; charset=utf-8"),
    );
    answer.insert(header::CONTENT_SECURITY_POLICY, policy);
    with_common(response, "no-store")
}

async fn asset(
    State(app): State<Arc<WebApp>>,
    Path(name): Path<String>,
    headers: HeaderMap,
) -> Response {
    if loopback(&headers).is_none() {
        return StatusCode::FORBIDDEN.into_response();
    }
    let Some(bytes) = app.asset(&name).await else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let mut response = bytes.into_response();
    response.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static(content_type(&name)),
    );
    with_common(response, "public, max-age=31536000, immutable")
}

fn loopback(headers: &HeaderMap) -> Option<&str> {
    loopback_host(headers)
        .then(|| headers.get(header::HOST)?.to_str().ok())
        .flatten()
}

/// The port part (`:PORT` or nothing) of a `localhost` Host: that page is
/// sent to the same port on 127.0.0.1, keeping the address's fragment.
fn named_loopback(headers: &HeaderMap) -> Option<String> {
    let host = headers.get(header::HOST)?.to_str().ok()?;
    let port = crate::core::trusted_origin::loopback_authority(host)?;
    host.starts_with("localhost")
        .then(|| port.map(|port| format!(":{port}")).unwrap_or_default())
}

fn with_common(mut response: Response, cache: &'static str) -> Response {
    let headers = response.headers_mut();
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static(cache));
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    headers.insert(
        header::REFERRER_POLICY,
        HeaderValue::from_static("no-referrer"),
    );
    response
}

fn content_type(name: &str) -> &'static str {
    match name.rsplit_once('.').map(|(_, extension)| extension) {
        Some("js" | "mjs") => "text/javascript; charset=utf-8",
        Some("css") => "text/css; charset=utf-8",
        Some("wasm") => "application/wasm",
        Some("json" | "map") => "application/json",
        Some("svg") => "image/svg+xml",
        Some("png") => "image/png",
        Some("jpg" | "jpeg") => "image/jpeg",
        Some("gif") => "image/gif",
        Some("webp") => "image/webp",
        Some("ico") => "image/x-icon",
        Some("woff2") => "font/woff2",
        Some("woff") => "font/woff",
        Some("ttf") => "font/ttf",
        Some("otf") => "font/otf",
        Some("mp3") => "audio/mpeg",
        Some("m4a") => "audio/mp4",
        Some("wav") => "audio/wav",
        Some("txt") => "text/plain; charset=utf-8",
        _ => "application/octet-stream",
    }
}

#[cfg(test)]
#[path = "../../../tests/web_app/http.rs"]
mod tests;
