use axum::extract::{Path, RawQuery, State};
use axum::http::{header, HeaderMap, HeaderValue, StatusCode};
use axum::response::Response;
use nessa_github_access::{RegistrationRefusal, Settled, REGISTRATION_TTL};

use super::browser_flow::{
    self, confirm_form, escape, page, single_param, unavailable, BrowserFlow, CallbackOutcome,
    ConfirmAction, CookieScope, FlowStep, PageOutcome, StartedAttempt,
};
use crate::product::ProductRouteState;

const COOKIES: CookieScope = CookieScope {
    prefix: "nessa-github-app-",
    insecure_path: "Path=/github-app",
};
const MAX_NONCE_BYTES: usize = 64;

pub async fn start_page(
    State(state): State<ProductRouteState>,
    Path(token): Path<String>,
) -> Response {
    browser_flow::start_page(&GitHubAppFlow(&state), &token)
}

pub async fn start(
    State(state): State<ProductRouteState>,
    headers: HeaderMap,
    Path(token): Path<String>,
) -> Response {
    browser_flow::start(&GitHubAppFlow(&state), &headers, &token)
}

pub async fn callback(
    State(state): State<ProductRouteState>,
    headers: HeaderMap,
    RawQuery(query): RawQuery,
) -> Response {
    browser_flow::callback(&GitHubAppFlow(&state), &headers, query.as_deref()).await
}

pub async fn confirm_page(
    State(state): State<ProductRouteState>,
    headers: HeaderMap,
    RawQuery(query): RawQuery,
) -> Response {
    browser_flow::confirm_page(&GitHubAppFlow(&state), &headers, query.as_deref())
}

pub async fn confirm_submit(
    State(state): State<ProductRouteState>,
    headers: HeaderMap,
    body: String,
) -> Response {
    browser_flow::confirm_submit(&GitHubAppFlow(&state), &headers, &body).await
}

struct GitHubAppFlow<'a>(&'a ProductRouteState);

impl BrowserFlow for GitHubAppFlow<'_> {
    type Nonce = String;
    type CallbackInput = String;

    fn cookies(&self) -> CookieScope {
        COOKIES
    }

    fn not_configured(&self, _step: FlowStep) -> Option<Response> {
        self.0.mcp.github_app.is_none().then(not_here)
    }

    fn secure(&self) -> bool {
        self.0
            .mcp
            .github_app
            .as_ref()
            .is_some_and(|registrations| registrations.site().secure())
    }

    fn site_origin(&self) -> Option<&url::Url> {
        self.0
            .mcp
            .github_app
            .as_ref()
            .map(|registrations| &registrations.site().origin)
    }

    fn parse_nonce(&self, raw: &str) -> Option<Self::Nonce> {
        plain(raw).then(|| raw.to_owned())
    }

    fn nonce_text(&self, nonce: &Self::Nonce) -> String {
        nonce.clone()
    }

    fn no_such_attempt(&self) -> Response {
        refused(RegistrationRefusal::NoSuchAttempt)
    }

    fn render_start_page(&self, token: &str) -> Response {
        let body = format!(
            "<p>A Nessa admin asked to register your organization's GitHub App. You will create it on GitHub, then confirm it here. Every team chat that has a GitHub App connector reaches GitHub as this App.</p><p>Continue only if you started this from Nessa yourself.</p><form method=post action=\"/github-app/start/{}\"><button name=action value=confirm>Continue</button></form>",
            escape(token)
        );
        page(
            StatusCode::OK,
            "Register the team GitHub App",
            "",
            Some(&body),
        )
    }

    fn begin_start(&self, token: &str) -> Result<StartedAttempt<Self::Nonce>, Box<Response>> {
        let Some(registrations) = self.0.mcp.github_app.as_ref() else {
            return Err(Box::new(not_here()));
        };
        let Some(form) = registrations.open_start(token) else {
            return Err(Box::new(refused(RegistrationRefusal::NoSuchAttempt)));
        };
        let github = registrations.site().github.origin().ascii_serialization();
        let body = format!(
            "<p>GitHub opens with the App filled in. You may rename it; keep it private. After you create it, GitHub sends you back here to confirm it.</p><form method=post action=\"{}\"><input type=hidden name=manifest value=\"{}\"><button name=action value=confirm>Create the App on GitHub</button></form>",
            escape(&form.action),
            escape(&form.manifest)
        );
        let mut response = page(StatusCode::OK, "Create the App on GitHub", "", Some(&body));
        if let Ok(policy) = HeaderValue::from_str(&format!(
            "default-src 'none'; style-src 'unsafe-inline'; form-action {github}; frame-ancestors 'none'"
        )) {
            response
                .headers_mut()
                .insert(header::CONTENT_SECURITY_POLICY, policy);
        }
        Ok(StartedAttempt {
            nonce: form.nonce,
            binder: form.binder,
            max_age_secs: REGISTRATION_TTL.as_secs(),
            response,
        })
    }

    fn parse_callback(
        &self,
        query: Option<&str>,
    ) -> Result<(Self::Nonce, Self::CallbackInput), Box<Response>> {
        let query = query.unwrap_or_default();
        let (Some(nonce), Some(code)) = (single_param(query, "state"), single_param(query, "code"))
        else {
            return Err(Box::new(refused(RegistrationRefusal::NoSuchAttempt)));
        };
        if !plain(&nonce) {
            return Err(Box::new(refused(RegistrationRefusal::NoSuchAttempt)));
        }
        Ok((nonce, code))
    }

    async fn deliver_callback(
        &self,
        nonce: &Self::Nonce,
        binder: Option<String>,
        code: Self::CallbackInput,
    ) -> CallbackOutcome {
        let Some(registrations) = self.0.mcp.github_app.as_ref() else {
            return CallbackOutcome::Reject {
                response: not_here(),
                clear_cookie: false,
            };
        };
        match registrations
            .deliver(nonce, binder.as_deref(), &code)
            .await
        {
            Ok(confirm) => CallbackOutcome::Redirect(confirm),
            Err(refusal) => CallbackOutcome::Reject {
                response: refused(refusal),
                clear_cookie: true,
            },
        }
    }

    fn invalid_callback_redirect(&self) -> Response {
        unavailable()
    }

    fn render_confirm_page(&self, nonce: &Self::Nonce, binder: Option<&str>) -> PageOutcome {
        let Some(registrations) = self.0.mcp.github_app.as_ref() else {
            return PageOutcome::keep(not_here());
        };
        let Some(pending) = registrations.pending(nonce, binder) else {
            return PageOutcome::keep(refused(RegistrationRefusal::NoSuchAttempt));
        };
        let form = confirm_form(
            "/github-app/confirm",
            nonce,
            &pending.confirm,
            "Use this App",
        );
        let body = format!(
            "<p>GitHub made the App <strong>{}</strong>, owned by <strong>{}</strong>.</p><p>Whoever owns the App can make new keys for it and reach every repository it is installed on. Confirm only if <strong>{}</strong> is your own account or your organization's.</p>{form}",
            escape(&pending.slug),
            escape(&pending.owner),
            escape(&pending.owner),
        );
        PageOutcome::keep(page(
            StatusCode::OK,
            "Confirm the GitHub App",
            "",
            Some(&body),
        ))
    }

    async fn submit_confirm(
        &self,
        nonce: &Self::Nonce,
        binder: Option<&str>,
        confirm: &str,
        action: ConfirmAction,
    ) -> PageOutcome {
        let Some(registrations) = self.0.mcp.github_app.as_ref() else {
            return PageOutcome::keep(not_here());
        };
        let accept = action == ConfirmAction::Confirm;
        let response = match registrations.settle(nonce, binder, confirm, accept).await {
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
        PageOutcome::end(response)
    }
}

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
