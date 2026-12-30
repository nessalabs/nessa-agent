use std::future::Future;

use axum::http::{header, HeaderMap, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};

const STYLE: &str = "body{font:15px/1.5 system-ui,sans-serif;max-width:32rem;margin:15vh auto;padding:0 1.5rem;color:#1d1d1f}h1{font-size:1.25rem;font-weight:600}p{color:#515154}strong{color:#1d1d1f}form{display:flex;gap:.75rem;margin-top:1.5rem}button{font:inherit;padding:.5rem 1rem;border-radius:.5rem;border:1px solid #c7c7cc;background:#fff}button[value=confirm]{background:#1d1d1f;color:#fff;border-color:#1d1d1f}";

#[derive(Clone, Copy)]
pub(super) struct CookieScope {
    pub(super) prefix: &'static str,
    pub(super) insecure_path: &'static str,
}

impl CookieScope {
    pub(super) fn jar(self, secure: bool, nonce: &str) -> (String, &'static str) {
        if secure {
            (format!("__Host-{}{nonce}", self.prefix), "Path=/; Secure")
        } else {
            (format!("{}{nonce}", self.prefix), self.insecure_path)
        }
    }

    pub(super) fn read(self, headers: &HeaderMap, secure: bool, nonce: &str) -> Option<String> {
        let (name, _) = self.jar(secure, nonce);
        headers
            .get_all(header::COOKIE)
            .iter()
            .filter_map(|value| value.to_str().ok())
            .flat_map(|value| value.split(';'))
            .filter_map(|pair| pair.trim().split_once('='))
            .find(|(key, _)| *key == name)
            .map(|(_, value)| value.to_owned())
    }

    pub(super) fn attach(
        self,
        response: &mut Response,
        secure: bool,
        nonce: &str,
        binder: &str,
        max_age_secs: u64,
    ) {
        let (name, scope) = self.jar(secure, nonce);
        let cookie =
            format!("{name}={binder}; {scope}; HttpOnly; SameSite=Lax; Max-Age={max_age_secs}");
        if let Ok(value) = HeaderValue::from_str(&cookie) {
            response.headers_mut().insert(header::SET_COOKIE, value);
        }
    }

    pub(super) fn clear(self, nonce: &str, mut response: Response) -> Response {
        for secure in [false, true] {
            let (name, scope) = self.jar(secure, nonce);
            let expired = format!("{name}=; {scope}; HttpOnly; SameSite=Lax; Max-Age=0");
            if let Ok(value) = HeaderValue::from_str(&expired) {
                response.headers_mut().append(header::SET_COOKIE, value);
            }
        }
        response
    }
}

#[derive(Clone, Copy)]
pub(super) enum FlowStep {
    StartPage,
    Start,
    Callback,
    ConfirmPage,
    ConfirmSubmit,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum ConfirmAction {
    Confirm,
    Cancel,
}

pub(super) struct StartedAttempt<N> {
    pub(super) nonce: N,
    pub(super) binder: String,
    pub(super) max_age_secs: u64,
    pub(super) response: Response,
}

pub(super) enum CallbackOutcome {
    Redirect(String),
    Reject {
        response: Response,
        clear_cookie: bool,
    },
}

pub(super) struct PageOutcome {
    pub(super) response: Response,
    pub(super) clear_cookie: bool,
}

impl PageOutcome {
    pub(super) fn keep(response: Response) -> Self {
        Self {
            response,
            clear_cookie: false,
        }
    }

    pub(super) fn end(response: Response) -> Self {
        Self {
            response,
            clear_cookie: true,
        }
    }
}

pub(super) trait BrowserFlow {
    type Nonce: Send + Sync;
    type CallbackInput: Send;

    fn cookies(&self) -> CookieScope;
    fn not_configured(&self, step: FlowStep) -> Option<Response>;
    fn secure(&self) -> bool;
    fn site_origin(&self) -> Option<&url::Url>;
    fn parse_nonce(&self, raw: &str) -> Option<Self::Nonce>;
    fn nonce_text(&self, nonce: &Self::Nonce) -> String;
    fn no_such_attempt(&self) -> Response;

    fn render_start_page(&self, token: &str) -> Response;
    fn begin_start(&self, token: &str) -> Result<StartedAttempt<Self::Nonce>, Box<Response>>;
    fn parse_callback(
        &self,
        query: Option<&str>,
    ) -> Result<(Self::Nonce, Self::CallbackInput), Box<Response>>;
    fn deliver_callback(
        &self,
        nonce: &Self::Nonce,
        binder: Option<String>,
        input: Self::CallbackInput,
    ) -> impl Future<Output = CallbackOutcome> + Send;
    fn invalid_callback_redirect(&self) -> Response;
    fn render_confirm_page(&self, nonce: &Self::Nonce, binder: Option<&str>) -> PageOutcome;
    fn submit_confirm(
        &self,
        nonce: &Self::Nonce,
        binder: Option<&str>,
        confirm: &str,
        action: ConfirmAction,
    ) -> impl Future<Output = PageOutcome> + Send;
}

pub(super) fn start_page<F: BrowserFlow>(flow: &F, token: &str) -> Response {
    if let Some(response) = flow.not_configured(FlowStep::StartPage) {
        return response;
    }
    flow.render_start_page(token)
}

pub(super) fn start<F: BrowserFlow>(flow: &F, headers: &HeaderMap, token: &str) -> Response {
    if let Some(response) = flow.not_configured(FlowStep::Start) {
        return response;
    }
    if !flow
        .site_origin()
        .is_some_and(|origin| same_origin(origin, headers))
    {
        return cross_site();
    }
    let mut started = match flow.begin_start(token) {
        Ok(started) => started,
        Err(response) => return *response,
    };
    flow.cookies().attach(
        &mut started.response,
        flow.secure(),
        &flow.nonce_text(&started.nonce),
        &started.binder,
        started.max_age_secs,
    );
    started.response
}

pub(super) async fn callback<F: BrowserFlow>(
    flow: &F,
    headers: &HeaderMap,
    query: Option<&str>,
) -> Response {
    if let Some(response) = flow.not_configured(FlowStep::Callback) {
        return response;
    }
    let (nonce, input) = match flow.parse_callback(query) {
        Ok(parsed) => parsed,
        Err(response) => return *response,
    };
    let nonce_text = flow.nonce_text(&nonce);
    let binder = flow.cookies().read(headers, flow.secure(), &nonce_text);
    match flow.deliver_callback(&nonce, binder, input).await {
        CallbackOutcome::Redirect(location) => {
            see_other(&location).unwrap_or_else(|| flow.invalid_callback_redirect())
        }
        CallbackOutcome::Reject {
            response,
            clear_cookie,
        } => {
            if clear_cookie {
                flow.cookies().clear(&nonce_text, response)
            } else {
                response
            }
        }
    }
}

pub(super) fn confirm_page<F: BrowserFlow>(
    flow: &F,
    headers: &HeaderMap,
    query: Option<&str>,
) -> Response {
    if let Some(response) = flow.not_configured(FlowStep::ConfirmPage) {
        return response;
    }
    let Some(nonce) = single_param(query.unwrap_or_default(), "attempt")
        .as_deref()
        .and_then(|raw| flow.parse_nonce(raw))
    else {
        return flow.no_such_attempt();
    };
    let nonce_text = flow.nonce_text(&nonce);
    let binder = flow.cookies().read(headers, flow.secure(), &nonce_text);
    let outcome = flow.render_confirm_page(&nonce, binder.as_deref());
    if outcome.clear_cookie {
        flow.cookies().clear(&nonce_text, outcome.response)
    } else {
        outcome.response
    }
}

pub(super) async fn confirm_submit<F: BrowserFlow>(
    flow: &F,
    headers: &HeaderMap,
    body: &str,
) -> Response {
    if let Some(response) = flow.not_configured(FlowStep::ConfirmSubmit) {
        return response;
    }
    if !flow
        .site_origin()
        .is_some_and(|origin| same_origin(origin, headers))
    {
        return cross_site();
    }
    let Some(submission) = parse_confirm_submission(body) else {
        return flow.no_such_attempt();
    };
    let Some(nonce) = flow.parse_nonce(&submission.attempt) else {
        return flow.no_such_attempt();
    };
    let nonce_text = flow.nonce_text(&nonce);
    let binder = flow.cookies().read(headers, flow.secure(), &nonce_text);
    let outcome = flow
        .submit_confirm(
            &nonce,
            binder.as_deref(),
            &submission.confirm,
            submission.action,
        )
        .await;
    if outcome.clear_cookie {
        flow.cookies().clear(&nonce_text, outcome.response)
    } else {
        outcome.response
    }
}

struct ConfirmSubmission {
    attempt: String,
    confirm: String,
    action: ConfirmAction,
}

fn parse_confirm_submission(body: &str) -> Option<ConfirmSubmission> {
    let (mut attempt, mut confirm, mut action) = (None, None, None);
    for (name, value) in url::form_urlencoded::parse(body.as_bytes()) {
        let slot = match name.as_ref() {
            "attempt" => &mut attempt,
            "confirm" => &mut confirm,
            "action" => &mut action,
            _ => continue,
        };
        if slot.replace(value.into_owned()).is_some() {
            return None;
        }
    }
    let action = match action?.as_str() {
        "confirm" => ConfirmAction::Confirm,
        "cancel" => ConfirmAction::Cancel,
        _ => return None,
    };
    Some(ConfirmSubmission {
        attempt: attempt?,
        confirm: confirm?,
        action,
    })
}

pub(super) fn single_param(encoded: &str, name: &str) -> Option<String> {
    let mut found = None;
    for (key, value) in url::form_urlencoded::parse(encoded.as_bytes()) {
        if key == name && found.replace(value.into_owned()).is_some() {
            return None;
        }
    }
    found
}

pub(super) fn same_origin(site_origin: &url::Url, headers: &HeaderMap) -> bool {
    let expected = site_origin.origin().ascii_serialization();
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

pub(super) fn see_other(location: &str) -> Option<Response> {
    let location = HeaderValue::from_str(location).ok()?;
    let mut response = StatusCode::SEE_OTHER.into_response();
    response.headers_mut().insert(header::LOCATION, location);
    redirected(response.headers_mut());
    Some(response)
}

pub(super) fn confirm_form(
    action_path: &str,
    nonce: &str,
    confirm: &str,
    confirm_label: &str,
) -> String {
    format!(
        "<form method=post action=\"{}\"><input type=hidden name=attempt value=\"{}\"><input type=hidden name=confirm value=\"{}\"><button name=action value=confirm>{}</button><button name=action value=cancel>Cancel</button></form>",
        escape(action_path),
        escape(nonce),
        escape(confirm),
        escape(confirm_label),
    )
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
        HeaderValue::from_static(
            "default-src 'none'; style-src 'unsafe-inline'; form-action 'self'; frame-ancestors 'none'",
        ),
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

#[cfg(test)]
mod tests {
    use super::*;

    const TEST_COOKIES: CookieScope = CookieScope {
        prefix: "nessa-test-",
        insecure_path: "Path=/test",
    };

    #[test]
    fn cookie_scope_reads_attaches_and_clears_both_schemes() {
        let mut response = StatusCode::OK.into_response();
        TEST_COOKIES.attach(&mut response, true, "abc", "binder1", 600);
        assert_eq!(
            response.headers().get(header::SET_COOKIE).unwrap(),
            "__Host-nessa-test-abc=binder1; Path=/; Secure; HttpOnly; SameSite=Lax; Max-Age=600"
        );

        let mut req_headers = HeaderMap::new();
        req_headers.append(
            header::COOKIE,
            HeaderValue::from_static("other=1; __Host-nessa-test-abc=binder1"),
        );
        assert_eq!(
            TEST_COOKIES.read(&req_headers, true, "abc").as_deref(),
            Some("binder1")
        );
        assert_eq!(TEST_COOKIES.read(&req_headers, false, "abc"), None);

        let cleared = TEST_COOKIES.clear("abc", StatusCode::OK.into_response());
        let set_cookies: Vec<&str> = cleared
            .headers()
            .get_all(header::SET_COOKIE)
            .iter()
            .map(|value| value.to_str().unwrap())
            .collect();
        assert_eq!(
            set_cookies,
            vec![
                "nessa-test-abc=; Path=/test; HttpOnly; SameSite=Lax; Max-Age=0",
                "__Host-nessa-test-abc=; Path=/; Secure; HttpOnly; SameSite=Lax; Max-Age=0",
            ]
        );
    }

    #[test]
    fn same_origin_requires_single_matching_origin_header() {
        let site = url::Url::parse("https://gateway.example.com/base").unwrap();

        let mut ok = HeaderMap::new();
        ok.insert(
            header::ORIGIN,
            HeaderValue::from_static("https://gateway.example.com"),
        );
        assert!(same_origin(&site, &ok));

        assert!(!same_origin(&site, &HeaderMap::new()));

        let mut wrong = HeaderMap::new();
        wrong.insert(
            header::ORIGIN,
            HeaderValue::from_static("https://evil.example.com"),
        );
        assert!(!same_origin(&site, &wrong));

        let mut duplicate = ok.clone();
        duplicate.append(
            header::ORIGIN,
            HeaderValue::from_static("https://gateway.example.com"),
        );
        assert!(!same_origin(&site, &duplicate));
    }

    #[test]
    fn single_param_and_confirm_submission_reject_duplicates_and_bad_actions() {
        assert_eq!(single_param("a=1&b=2", "a").as_deref(), Some("1"));
        assert_eq!(single_param("a=1&a=2", "a"), None);

        let parsed =
            parse_confirm_submission("attempt=n1&confirm=c1&action=confirm&extra=ignored").unwrap();
        assert_eq!(parsed.attempt, "n1");
        assert_eq!(parsed.confirm, "c1");
        assert!(parsed.action == ConfirmAction::Confirm);

        let cancelled = parse_confirm_submission("attempt=n1&confirm=c1&action=cancel").unwrap();
        assert!(cancelled.action == ConfirmAction::Cancel);

        assert!(parse_confirm_submission("attempt=n1&confirm=c1&action=other").is_none());
        assert!(
            parse_confirm_submission("attempt=n1&attempt=n2&confirm=c1&action=confirm").is_none()
        );
        assert!(parse_confirm_submission("attempt=n1&action=confirm").is_none());
    }

    #[test]
    fn see_other_sets_redirect_and_security_headers() {
        let response = see_other("https://idp.example.com/auth").unwrap();
        assert_eq!(response.status(), StatusCode::SEE_OTHER);
        assert_eq!(
            response.headers().get(header::LOCATION).unwrap(),
            "https://idp.example.com/auth"
        );
        assert_eq!(
            response.headers().get(header::REFERRER_POLICY).unwrap(),
            "no-referrer"
        );
        assert_eq!(
            response.headers().get(header::CACHE_CONTROL).unwrap(),
            "no-store"
        );
        assert_eq!(
            response.headers().get(header::X_FRAME_OPTIONS).unwrap(),
            "DENY"
        );
        assert!(see_other("https://bad\r\nheader").is_none());
    }
}
