use axum::extract::{Path, RawQuery, State};
use axum::http::{header, HeaderMap, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};

use super::consent::{cross_site, escape, guarded, page, redirected, unavailable};
use crate::github::application::{
    AppRegistrations, RegistrationRefusal, Settled, REGISTRATION_TTL,
};
use crate::product::ProductRouteState;

const COOKIE_PREFIX: &str = "nessa-github-app-";
const MAX_NONCE_BYTES: usize = 64;

fn not_here() -> Response {
    page(
        StatusCode::NOT_FOUND,
        "Nothing to open",
        "A team GitHub App is not set up on this gateway.",
        None,
    )
}

fn plain(text: &str) -> bool {
    !text.is_empty()
        && text.len() <= MAX_NONCE_BYTES
        && text.bytes().all(|byte| byte.is_ascii_alphanumeric())
}

fn same_origin(registrations: &AppRegistrations, headers: &HeaderMap) -> bool {
    let expected = registrations.site().origin.origin().ascii_serialization();
    let mut origins = headers.get_all(header::ORIGIN).iter();
    matches!(
        (origins.next(), origins.next()),
        (Some(origin), None) if origin.as_bytes() == expected.as_bytes()
    )
}

fn jar(secure: bool, nonce: &str) -> (String, &'static str) {
    if secure {
        (format!("__Host-{COOKIE_PREFIX}{nonce}"), "Path=/; Secure")
    } else {
        (format!("{COOKIE_PREFIX}{nonce}"), "Path=/github-app")
    }
}

fn cookie(headers: &HeaderMap, secure: bool, nonce: &str) -> Option<String> {
    let (name, _) = jar(secure, nonce);
    headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|value| value.split(';'))
        .filter_map(|pair| pair.trim().split_once('='))
        .find(|(key, _)| *key == name)
        .map(|(_, value)| value.to_owned())
}

fn ended(nonce: &str, mut response: Response) -> Response {
    for secure in [false, true] {
        let (name, scope) = jar(secure, nonce);
        let expired = format!("{name}=; {scope}; HttpOnly; SameSite=Lax; Max-Age=0");
        if let Ok(value) = HeaderValue::from_str(&expired) {
            response.headers_mut().append(header::SET_COOKIE, value);
        }
    }
    response
}

fn refused(refusal: RegistrationRefusal) -> Response {
    let (status, title, text) = match refusal {
        RegistrationRefusal::NoSuchAttempt => (
            StatusCode::NOT_FOUND,
            "This registration has ended",
            "Start registering the GitHub App again from Nessa.",
        ),
        RegistrationRefusal::OtherBrowser => (
            StatusCode::FORBIDDEN,
            "This registration belongs to another browser",
            "Only the browser that opened the registration link can finish it. Nothing was kept, and the registration has ended.",
        ),
        RegistrationRefusal::Expired => (
            StatusCode::GONE,
            "This registration expired",
            "Start registering the GitHub App again from Nessa.",
        ),
        RegistrationRefusal::ConversionFailed => (
            StatusCode::BAD_GATEWAY,
            "GitHub did not hand over the App",
            "GitHub refused the code or could not be reached. Nothing was kept. If GitHub shows the new App, delete it there and start again.",
        ),
        RegistrationRefusal::Unavailable => return unavailable(),
    };
    page(status, title, text, None)
}

fn query_value(query: &str, name: &str) -> Option<String> {
    let mut found = None;
    for (key, value) in url::form_urlencoded::parse(query.as_bytes()) {
        if key == name && found.replace(value.into_owned()).is_some() {
            return None;
        }
    }
    found
}

pub async fn start_page(
    State(state): State<ProductRouteState>,
    Path(token): Path<String>,
) -> Response {
    if state.mcp.github_app.is_none() {
        return not_here();
    }
    let body = format!(
        "<p>A Nessa admin asked to register your organization's GitHub App. You will create it on GitHub, then confirm it here. Every team chat that has a GitHub App connector reaches GitHub as this App.</p><p>Continue only if you started this from Nessa yourself.</p><form method=post action=\"/github-app/start/{}\"><button name=action value=confirm>Continue</button></form>",
        escape(&token)
    );
    page(
        StatusCode::OK,
        "Register the team GitHub App",
        "",
        Some(&body),
    )
}

pub async fn start(
    State(state): State<ProductRouteState>,
    headers: HeaderMap,
    Path(token): Path<String>,
) -> Response {
    let Some(registrations) = state.mcp.github_app.as_ref() else {
        return not_here();
    };
    if !same_origin(registrations, &headers) {
        return cross_site();
    }
    let Some(form) = registrations.open_start(&token) else {
        return refused(RegistrationRefusal::NoSuchAttempt);
    };
    let github = registrations.site().github.origin().ascii_serialization();
    let body = format!(
        "<p>GitHub opens with the App filled in. You may rename it; keep it private. After you create it, GitHub sends you back here to confirm it.</p><form method=post action=\"{}\"><input type=hidden name=manifest value=\"{}\"><button name=action value=confirm>Create the App on GitHub</button></form>",
        escape(&form.action),
        escape(&form.manifest)
    );
    let mut response = page(StatusCode::OK, "Create the App on GitHub", "", Some(&body));
    let (name, scope) = jar(registrations.site().secure(), &form.nonce);
    let cookie = format!(
        "{name}={}; {scope}; HttpOnly; SameSite=Lax; Max-Age={}",
        form.binder,
        REGISTRATION_TTL.as_secs(),
    );
    let headers = response.headers_mut();
    if let Ok(cookie) = HeaderValue::from_str(&cookie) {
        headers.insert(header::SET_COOKIE, cookie);
    }
    if let Ok(policy) = HeaderValue::from_str(&format!(
        "default-src 'none'; style-src 'unsafe-inline'; form-action {github}; frame-ancestors 'none'"
    )) {
        headers.insert(header::CONTENT_SECURITY_POLICY, policy);
    }
    response
}

pub async fn callback(
    State(state): State<ProductRouteState>,
    headers: HeaderMap,
    RawQuery(query): RawQuery,
) -> Response {
    let Some(registrations) = state.mcp.github_app.as_ref() else {
        return not_here();
    };
    let query = query.unwrap_or_default();
    let (Some(nonce), Some(code)) = (query_value(&query, "state"), query_value(&query, "code"))
    else {
        return refused(RegistrationRefusal::NoSuchAttempt);
    };
    if !plain(&nonce) {
        return refused(RegistrationRefusal::NoSuchAttempt);
    }
    let binder = cookie(&headers, registrations.site().secure(), &nonce);
    match registrations
        .deliver(&nonce, binder.as_deref(), &code)
        .await
    {
        Ok(confirm) => match HeaderValue::from_str(&confirm) {
            Ok(location) => {
                let mut response = StatusCode::SEE_OTHER.into_response();
                response.headers_mut().insert(header::LOCATION, location);
                redirected(response.headers_mut());
                response
            }
            Err(_) => unavailable(),
        },
        Err(refusal) => ended(&nonce, refused(refusal)),
    }
}

pub async fn confirm_page(
    State(state): State<ProductRouteState>,
    headers: HeaderMap,
    RawQuery(query): RawQuery,
) -> Response {
    let Some(registrations) = state.mcp.github_app.as_ref() else {
        return not_here();
    };
    let Some(nonce) = query_value(&query.unwrap_or_default(), "attempt").filter(|n| plain(n))
    else {
        return refused(RegistrationRefusal::NoSuchAttempt);
    };
    let binder = cookie(&headers, registrations.site().secure(), &nonce);
    let Some(pending) = registrations.pending(&nonce, binder.as_deref()) else {
        return refused(RegistrationRefusal::NoSuchAttempt);
    };
    let body = format!(
        "<p>GitHub made the App <strong>{}</strong>, owned by <strong>{}</strong>.</p><p>Whoever owns the App can make new keys for it and reach every repository it is installed on. Confirm only if <strong>{}</strong> is your own account or your organization's.</p><form method=post action=\"/github-app/confirm\"><input type=hidden name=attempt value=\"{}\"><input type=hidden name=confirm value=\"{}\"><button name=action value=confirm>Use this App</button><button name=action value=cancel>Cancel</button></form>",
        escape(&pending.slug),
        escape(&pending.owner),
        escape(&pending.owner),
        escape(&nonce),
        escape(&pending.confirm)
    );
    page(StatusCode::OK, "Confirm the GitHub App", "", Some(&body))
}

pub async fn confirm_submit(
    State(state): State<ProductRouteState>,
    headers: HeaderMap,
    body: String,
) -> Response {
    let Some(registrations) = state.mcp.github_app.as_ref() else {
        return not_here();
    };
    if !same_origin(registrations, &headers) {
        return cross_site();
    }
    let (Some(nonce), Some(confirm), Some(action)) = (
        query_value(&body, "attempt").filter(|n| plain(n)),
        query_value(&body, "confirm"),
        query_value(&body, "action"),
    ) else {
        return refused(RegistrationRefusal::NoSuchAttempt);
    };
    let binder = cookie(&headers, registrations.site().secure(), &nonce);
    let accept = match action.as_str() {
        "confirm" => true,
        "cancel" => false,
        _ => return refused(RegistrationRefusal::NoSuchAttempt),
    };
    let settled = registrations
        .settle(&nonce, binder.as_deref(), &confirm, accept)
        .await;
    let response = match settled {
        Ok(Settled::Registered { slug, install_url }) => {
            let body = format!(
                "<p>Your organization's GitHub App is <strong>{}</strong>.</p><p><a href=\"{}\">Install it on the repositories your teams use</a>, then add each installation as a GitHub App connector in Nessa.</p>",
                escape(&slug),
                escape(&install_url)
            );
            page(StatusCode::OK, "GitHub App registered", "", Some(&body))
        }
        Ok(Settled::AlreadyRegistered) => page(
            StatusCode::CONFLICT,
            "A GitHub App is already registered",
            "Your organization already has its GitHub App, so this one was not kept. Delete the new App on GitHub.",
            None,
        ),
        Ok(Settled::Cancelled) => page(
            StatusCode::OK,
            "Nothing was kept",
            "The App was not registered. Delete it on GitHub if you do not need it.",
            None,
        ),
        Err(refusal) => refused(refusal),
    };
    let mut response = ended(&nonce, response);
    guarded(response.headers_mut());
    response
}
