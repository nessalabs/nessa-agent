use axum::extract::{Path, RawQuery, State};
use axum::http::{header, HeaderMap, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use nessa_mcp_authorization::application::team_owner::{
    ConfirmAnswer, StartFailure, TeamConnectorOwner,
};
use nessa_mcp_authorization::domain::{Arrival, AttemptNonce, CallbackRefusal, ATTEMPT_TTL_MS};
use nessa_mcp_authorization::infrastructure::central_callback::ConsentCallbackQuery;

use crate::product::ProductRouteState;

const COOKIE_PREFIX: &str = "nessa-consent-";
const STYLE: &str = "body{font:15px/1.5 system-ui,sans-serif;max-width:32rem;margin:15vh auto;padding:0 1.5rem;color:#1d1d1f}h1{font-size:1.25rem;font-weight:600}p{color:#515154}strong{color:#1d1d1f}form{display:flex;gap:.75rem;margin-top:1.5rem}button{font:inherit;padding:.5rem 1rem;border-radius:.5rem;border:1px solid #c7c7cc;background:#fff}button[value=confirm]{background:#1d1d1f;color:#fff;border-color:#1d1d1f}";

pub async fn start_page(
    State(state): State<ProductRouteState>,
    Path(token): Path<String>,
) -> Response {
    let Some(team) = state.mcp.team.as_ref() else {
        return page(
            StatusCode::NOT_FOUND,
            "Nothing to open",
            "Team connectors are not set up on this gateway.",
            None,
        );
    };
    let Some(starting) = team.starting(&token) else {
        return used();
    };
    if origin_of(&starting.consent_url).is_none() {
        return page(
            StatusCode::BAD_GATEWAY,
            "Consent could not start",
            "The provider's consent address is not usable.",
            None,
        );
    };
    let body = format!(
        "<p>A Nessa admin asked to connect <strong>{}</strong> at <strong>{}</strong> for their team. You will sign in at <strong>{}</strong>, and every team chat that attaches this connector will act as the account you choose.</p><p>Continue only if you started this from Nessa yourself.</p><form method=post action=\"/oauth/start/{}\"><button name=action value=confirm>Continue to sign in</button></form>",
        escape(&starting.connector_name),
        escape(&host_of(&starting.resource)),
        escape(&host_of(&starting.consent_url)),
        escape(&token)
    );
    let mut response = page(StatusCode::OK, "Connect a team connector", "", Some(&body));
    response.headers_mut().insert(
        header::CONTENT_SECURITY_POLICY,
        HeaderValue::from_static("default-src 'none'; style-src 'unsafe-inline'; form-action 'self' https:; frame-ancestors 'none'"),
    );
    response
}

pub async fn start(
    State(state): State<ProductRouteState>,
    headers: HeaderMap,
    Path(token): Path<String>,
) -> Response {
    let Some(team) = state.mcp.team.as_ref() else {
        return page(
            StatusCode::NOT_FOUND,
            "Nothing to open",
            "Team connectors are not set up on this gateway.",
            None,
        );
    };
    if !same_origin(team, &headers) {
        return cross_site();
    }
    let (nonce, consent, binder) = match team.open_start(&token) {
        Ok(opened) => opened,
        Err(StartFailure::Used) => return used(),
        Err(StartFailure::Unavailable) => return unavailable(),
    };
    let Ok(location) = HeaderValue::from_str(&consent) else {
        return page(
            StatusCode::BAD_GATEWAY,
            "Consent could not start",
            "The provider's consent address is not usable.",
            None,
        );
    };
    let (name, scope) = jar(secure(&state), &nonce);
    let cookie = format!(
        "{name}={}; {scope}; HttpOnly; SameSite=Lax; Max-Age={}",
        binder.text(),
        ATTEMPT_TTL_MS / 1000,
    );
    let mut response = StatusCode::SEE_OTHER.into_response();
    let headers = response.headers_mut();
    headers.insert(header::LOCATION, location);
    if let Ok(cookie) = HeaderValue::from_str(&cookie) {
        headers.insert(header::SET_COOKIE, cookie);
    }
    redirected(headers);
    response
}

pub async fn callback(
    State(state): State<ProductRouteState>,
    headers: HeaderMap,
    RawQuery(query): RawQuery,
) -> Response {
    let Some(host) = state.mcp.consent_host.as_ref() else {
        return page(
            StatusCode::NOT_FOUND,
            "Nothing to finish",
            "Team connectors are not set up on this gateway.",
            None,
        );
    };
    let Some(mut query) = query.as_deref().and_then(ConsentCallbackQuery::from_query) else {
        return page(
            StatusCode::BAD_REQUEST,
            "Consent did not finish",
            "The provider's answer could not be read.",
            None,
        );
    };
    query.binder = cookie(&headers, secure(&state), &query.state.nonce);
    let nonce = query.state.nonce;
    match host.deliver(query).await {
        Ok(confirm) => match HeaderValue::from_str(confirm.as_str()) {
            Ok(location) => {
                let mut response = StatusCode::SEE_OTHER.into_response();
                response.headers_mut().insert(header::LOCATION, location);
                redirected(response.headers_mut());
                response
            }
            Err(_) => page(
                StatusCode::BAD_GATEWAY,
                "Consent did not finish",
                "Try connecting again.",
                None,
            ),
        },
        Err(CallbackRefusal::OtherBrowser) => ended(&nonce, refused(CallbackRefusal::OtherBrowser)),
        Err(refusal) => refused(refusal),
    }
}

pub async fn confirm_page(
    State(state): State<ProductRouteState>,
    headers: HeaderMap,
    RawQuery(query): RawQuery,
) -> Response {
    let Some(team) = state.mcp.team.as_ref() else {
        return page(
            StatusCode::NOT_FOUND,
            "Nothing to confirm",
            "Team connectors are not set up on this gateway.",
            None,
        );
    };
    let Some(nonce) = attempt_of(query.as_deref().unwrap_or_default()) else {
        return refused(CallbackRefusal::NoSuchAttempt);
    };
    let binder = cookie(&headers, secure(&state), &nonce);
    match team.arrive(&nonce, binder.as_deref()) {
                Arrival::Show {
            account,
            issuer,
            connector,
            resource,
            confirm,
        } => {
            let account = format!(
                "Signed in at <strong>{}</strong> as <strong>{}</strong>.",
                escape(&host_of(&issuer)),
                escape(&account)
            );
            let body = format!(
                "<p>{account}</p><p>Connector <strong>{}</strong> at <strong>{}</strong> will use this account for every team chat that attaches it. Confirm only if you started this from Nessa yourself.</p><form method=post action=\"/oauth/confirm\"><input type=hidden name=attempt value=\"{}\"><input type=hidden name=confirm value=\"{}\"><button name=action value=confirm>Use this account</button><button name=action value=cancel>Cancel</button></form>",
                escape(&connector),
                escape(&host_of(&resource)),
                nonce.text(),
                confirm.text()
            );
            page(StatusCode::OK, "Confirm the account", "", Some(&body))
        }
        Arrival::Exchanging => {
            let mut response = page(StatusCode::OK, "Finishing consent", "This page refreshes in a moment.", None);
            response
                .headers_mut()
                .insert(header::REFRESH, HeaderValue::from_static("1"));
            response
        }
        Arrival::Failed => ended(&nonce, page(StatusCode::OK, "Consent did not finish", "The provider refused or the code could not be exchanged. Nothing was kept.", None)),
        Arrival::Refused => ended(&nonce, page(StatusCode::FORBIDDEN, "This consent belongs to another browser", "Only the browser that opened the consent link can finish it. Nothing was kept, and the attempt has ended.", None)),
                Arrival::NoSuchAttempt => refused(CallbackRefusal::NoSuchAttempt),
        Arrival::Unnamed => ended(&nonce, page(StatusCode::OK, "Consent did not finish", "The provider did not say which account signed in, so Nessa cannot keep it. Nothing was kept.", None)),
        Arrival::Unavailable => unavailable(),
    }
}

pub async fn confirm_submit(
    State(state): State<ProductRouteState>,
    headers: HeaderMap,
    body: String,
) -> Response {
    let Some(team) = state.mcp.team.as_ref() else {
        return page(
            StatusCode::NOT_FOUND,
            "Nothing to confirm",
            "Team connectors are not set up on this gateway.",
            None,
        );
    };
    if !same_origin(team, &headers) {
        return cross_site();
    }
    let (mut attempt, mut confirm, mut action) = (None, None, None);
    for (name, value) in url::form_urlencoded::parse(body.as_bytes()) {
        let slot = match name.as_ref() {
            "attempt" => &mut attempt,
            "confirm" => &mut confirm,
            "action" => &mut action,
            _ => continue,
        };
        if slot.replace(value.into_owned()).is_some() {
            return refused(CallbackRefusal::NoSuchAttempt);
        }
    }
    let (Some(nonce), Some(confirm), Some(action)) = (
        attempt.as_deref().and_then(AttemptNonce::parse),
        confirm,
        action,
    ) else {
        return refused(CallbackRefusal::NoSuchAttempt);
    };
    let Some(binder) = cookie(&headers, secure(&state), &nonce) else {
        return refused(CallbackRefusal::NoSuchAttempt);
    };
    if action == "cancel" {
        if !team.cancel(&nonce, &binder) {
            return refused(CallbackRefusal::NoSuchAttempt);
        }
        return ended(
            &nonce,
            page(
                StatusCode::OK,
                "Cancelled",
                "Nothing was kept. You can close this tab.",
                None,
            ),
        );
    }
    if action != "confirm" {
        return refused(CallbackRefusal::NoSuchAttempt);
    }
    match team.confirm(&nonce, &binder, &confirm).await {
        ConfirmAnswer::Stored { .. } => ended(
            &nonce,
            page(
                StatusCode::OK,
                "Connected",
                "Team chats that attach this connector can use it now. You can close this tab.",
                None,
            ),
        ),
        ConfirmAnswer::NoSuchAttempt => refused(CallbackRefusal::NoSuchAttempt),
        ConfirmAnswer::StoreUnavailable => ended(
            &nonce,
            page(
                StatusCode::SERVICE_UNAVAILABLE,
                "Not saved",
                "The credential store could not be written. Connect again.",
                None,
            ),
        ),
    }
}

fn same_origin(team: &TeamConnectorOwner, headers: &HeaderMap) -> bool {
    let expected = team.site().origin.origin().ascii_serialization();
    let mut origins = headers.get_all(header::ORIGIN).iter();
    matches!(
        (origins.next(), origins.next()),
        (Some(origin), None) if origin.as_bytes() == expected.as_bytes()
    )
}

pub(super) fn cross_site() -> Response {
    page(
        StatusCode::FORBIDDEN,
        "Open this from Nessa",
        "This step only works from a page this gateway showed you. Nothing was changed.",
        None,
    )
}

pub(super) fn unavailable() -> Response {
    page(
        StatusCode::SERVICE_UNAVAILABLE,
        "Try again",
        "The gateway could not finish this step right now. Nothing was kept.",
        None,
    )
}

fn used() -> Response {
    page(
        StatusCode::NOT_FOUND,
        "This link was already used",
        "A consent link opens once. Ask Nessa to connect the connector again.",
        None,
    )
}

fn host_of(address: &str) -> String {
    url::Url::parse(address)
        .ok()
        .and_then(|url| url.host_str().map(str::to_owned))
        .unwrap_or_else(|| address.to_owned())
}

fn origin_of(address: &str) -> Option<String> {
    let url = url::Url::parse(address).ok()?;
    let origin = url.origin();
    origin.is_tuple().then(|| origin.ascii_serialization())
}

fn refused(refusal: CallbackRefusal) -> Response {
    let (status, title, text) = match refusal {
        CallbackRefusal::UnknownDeployment => (StatusCode::NOT_FOUND, "Unknown gateway", "This consent was started on another gateway."),
        CallbackRefusal::NoSuchAttempt | CallbackRefusal::Superseded => (StatusCode::NOT_FOUND, "This consent has ended", "It was finished, replaced by a newer one, or opened in another browser. Connect again from Nessa."),
        CallbackRefusal::Expired => (StatusCode::GONE, "This consent expired", "Connect again from Nessa."),
        CallbackRefusal::LeaderUnreachable => (StatusCode::SERVICE_UNAVAILABLE, "Try again", "The gateway that started this consent cannot be reached right now."),
        CallbackRefusal::OtherBrowser => (StatusCode::FORBIDDEN, "This consent belongs to another browser", "Only the browser that pressed Continue can finish it. Nothing was kept, and the attempt has ended."),
    };
    page(status, title, text, None)
}

fn attempt_of(query: &str) -> Option<AttemptNonce> {
    let mut found = None;
    for (name, value) in url::form_urlencoded::parse(query.as_bytes()) {
        if name == "attempt" && found.replace(value.into_owned()).is_some() {
            return None;
        }
    }
    AttemptNonce::parse(&found?)
}

fn secure(state: &ProductRouteState) -> bool {
    state
        .mcp
        .team
        .as_ref()
        .is_some_and(|team| team.site().origin.scheme() == "https")
}

fn jar(secure: bool, nonce: &AttemptNonce) -> (String, &'static str) {
    if secure {
        (
            format!("__Host-{COOKIE_PREFIX}{}", nonce.text()),
            "Path=/; Secure",
        )
    } else {
        (format!("{COOKIE_PREFIX}{}", nonce.text()), "Path=/oauth")
    }
}

fn cookie(headers: &HeaderMap, secure: bool, nonce: &AttemptNonce) -> Option<String> {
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

fn ended(nonce: &AttemptNonce, mut response: Response) -> Response {
    for secure in [false, true] {
        let (name, scope) = jar(secure, nonce);
        let expired = format!("{name}=; {scope}; HttpOnly; SameSite=Lax; Max-Age=0");
        if let Ok(value) = HeaderValue::from_str(&expired) {
            response.headers_mut().append(header::SET_COOKIE, value);
        }
    }
    response
}

pub(super) fn redirected(headers: &mut HeaderMap) {
    guarded(headers);
    headers.insert(
        header::REFERRER_POLICY,
        HeaderValue::from_static("no-referrer"),
    );
}

pub(super) fn guarded(headers: &mut HeaderMap) {
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    headers.insert(
        header::REFERRER_POLICY,
        HeaderValue::from_static("same-origin"),
    );
    headers.insert(header::X_FRAME_OPTIONS, HeaderValue::from_static("DENY"));
    headers.insert(
        header::CONTENT_SECURITY_POLICY,
        HeaderValue::from_static("default-src 'none'; style-src 'unsafe-inline'; form-action 'self'; frame-ancestors 'none'"),
    );
}

pub(super) fn page(status: StatusCode, title: &str, text: &str, body: Option<&str>) -> Response {
    let paragraph = if text.is_empty() {
        String::new()
    } else {
        format!("<p>{}</p>", escape(text))
    };
    let html = format!(
        "<!doctype html><html lang=en><meta charset=utf-8><meta name=viewport content=\"width=device-width,initial-scale=1\"><title>{0}</title><style>{STYLE}</style><h1>{0}</h1>{paragraph}{1}</html>",
        escape(title),
        body.unwrap_or_default()
    );
    let mut response = (status, html).into_response();
    let headers = response.headers_mut();
    headers.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/html; charset=utf-8"),
    );
    guarded(headers);
    response
}

pub(super) fn escape(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for character in text.chars() {
        match character {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '"' => escaped.push_str("&quot;"),
            '\'' => escaped.push_str("&#39;"),
            other => escaped.push(other),
        }
    }
    escaped
}
