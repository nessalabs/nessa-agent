use axum::extract::{Path, RawQuery, State};
use axum::http::{header, HeaderMap, HeaderValue, StatusCode};
use axum::response::Response;
use nessa_mcp_authorization::application::team_owner::{ConfirmAnswer, StartFailure};
use nessa_mcp_authorization::domain::{Arrival, AttemptNonce, CallbackRefusal, ATTEMPT_TTL_MS};
use nessa_mcp_authorization::infrastructure::central_callback::ConsentCallbackQuery;

use super::browser_flow::{
    self, confirm_form, escape, page, see_other, unavailable, BrowserFlow, CallbackOutcome,
    ConfirmAction, CookieScope, FlowStep, PageOutcome, StartedAttempt,
};
use crate::product::ProductRouteState;

const COOKIES: CookieScope = CookieScope {
    prefix: "nessa-consent-",
    insecure_path: "Path=/oauth",
};

pub async fn start_page(
    State(state): State<ProductRouteState>,
    Path(token): Path<String>,
) -> Response {
    browser_flow::start_page(&ConsentFlow(&state), &token)
}

pub async fn start(
    State(state): State<ProductRouteState>,
    headers: HeaderMap,
    Path(token): Path<String>,
) -> Response {
    browser_flow::start(&ConsentFlow(&state), &headers, &token)
}

pub async fn callback(
    State(state): State<ProductRouteState>,
    headers: HeaderMap,
    RawQuery(query): RawQuery,
) -> Response {
    browser_flow::callback(&ConsentFlow(&state), &headers, query.as_deref()).await
}

pub async fn confirm_page(
    State(state): State<ProductRouteState>,
    headers: HeaderMap,
    RawQuery(query): RawQuery,
) -> Response {
    browser_flow::confirm_page(&ConsentFlow(&state), &headers, query.as_deref())
}

pub async fn confirm_submit(
    State(state): State<ProductRouteState>,
    headers: HeaderMap,
    body: String,
) -> Response {
    browser_flow::confirm_submit(&ConsentFlow(&state), &headers, &body).await
}

struct ConsentFlow<'a>(&'a ProductRouteState);

impl BrowserFlow for ConsentFlow<'_> {
    type Nonce = AttemptNonce;
    type CallbackInput = ConsentCallbackQuery;

    fn cookies(&self) -> CookieScope {
        COOKIES
    }

    fn not_configured(&self, step: FlowStep) -> Option<Response> {
        match step {
            FlowStep::Callback => self
                .0
                .mcp
                .consent_host
                .is_none()
                .then(|| not_here("Nothing to finish")),
            FlowStep::StartPage | FlowStep::Start => self
                .0
                .mcp
                .team
                .is_none()
                .then(|| not_here("Nothing to open")),
            FlowStep::ConfirmPage | FlowStep::ConfirmSubmit => self
                .0
                .mcp
                .team
                .is_none()
                .then(|| not_here("Nothing to confirm")),
        }
    }

    fn secure(&self) -> bool {
        self.0
            .mcp
            .team
            .as_ref()
            .is_some_and(|team| team.site().origin.scheme() == "https")
    }

    fn site_origin(&self) -> Option<&url::Url> {
        self.0.mcp.team.as_ref().map(|team| &team.site().origin)
    }

    fn parse_nonce(&self, raw: &str) -> Option<Self::Nonce> {
        AttemptNonce::parse(raw)
    }

    fn nonce_text(&self, nonce: &Self::Nonce) -> String {
        nonce.text()
    }

    fn no_such_attempt(&self) -> Response {
        refused(CallbackRefusal::NoSuchAttempt)
    }

    fn render_start_page(&self, token: &str) -> Response {
        let Some(team) = self.0.mcp.team.as_ref() else {
            return not_here("Nothing to open");
        };
        let Some(starting) = team.starting(token) else {
            return used();
        };
        if origin_of(&starting.consent_url).is_none() {
            return unusable_consent_url();
        }
        let body = format!(
            "<p>A Nessa admin asked to connect <strong>{}</strong> at <strong>{}</strong> for their team. You will sign in at <strong>{}</strong>, and every team chat that attaches this connector will act as the account you choose.</p><p>Continue only if you started this from Nessa yourself.</p><form method=post action=\"/oauth/start/{}\"><button name=action value=confirm>Continue to sign in</button></form>",
            escape(&starting.connector_name),
            escape(&host_of(&starting.resource)),
            escape(&host_of(&starting.consent_url)),
            escape(token)
        );
        let mut response = page(StatusCode::OK, "Connect a team connector", "", Some(&body));
        response.headers_mut().insert(
            header::CONTENT_SECURITY_POLICY,
            HeaderValue::from_static(
                "default-src 'none'; style-src 'unsafe-inline'; form-action 'self' https:; frame-ancestors 'none'",
            ),
        );
        response
    }

    fn begin_start(&self, token: &str) -> Result<StartedAttempt<Self::Nonce>, Box<Response>> {
        let Some(team) = self.0.mcp.team.as_ref() else {
            return Err(Box::new(not_here("Nothing to open")));
        };
        let (nonce, consent, binder) = match team.open_start(token) {
            Ok(opened) => opened,
            Err(StartFailure::Used) => return Err(Box::new(used())),
            Err(StartFailure::Unavailable) => return Err(Box::new(unavailable())),
        };
        let Some(response) = see_other(&consent) else {
            return Err(Box::new(unusable_consent_url()));
        };
        Ok(StartedAttempt {
            nonce,
            binder: binder.text().to_owned(),
            max_age_secs: ATTEMPT_TTL_MS / 1000,
            response,
        })
    }

    fn parse_callback(
        &self,
        query: Option<&str>,
    ) -> Result<(Self::Nonce, Self::CallbackInput), Box<Response>> {
        let Some(query) = query.and_then(ConsentCallbackQuery::from_query) else {
            return Err(Box::new(page(
                StatusCode::BAD_REQUEST,
                "Consent did not finish",
                "The provider's answer could not be read.",
                None,
            )));
        };
        Ok((query.state.nonce, query))
    }

    async fn deliver_callback(
        &self,
        _nonce: &Self::Nonce,
        binder: Option<String>,
        mut query: Self::CallbackInput,
    ) -> CallbackOutcome {
        let Some(host) = self.0.mcp.consent_host.as_ref() else {
            return CallbackOutcome::Reject {
                response: not_here("Nothing to finish"),
                clear_cookie: false,
            };
        };
        query.binder = binder;
        match host.deliver(query).await {
            Ok(confirm) => CallbackOutcome::Redirect(confirm.as_str().to_owned()),
            Err(CallbackRefusal::OtherBrowser) => CallbackOutcome::Reject {
                response: refused(CallbackRefusal::OtherBrowser),
                clear_cookie: true,
            },
            Err(refusal) => CallbackOutcome::Reject {
                response: refused(refusal),
                clear_cookie: false,
            },
        }
    }

    fn invalid_callback_redirect(&self) -> Response {
        page(
            StatusCode::BAD_GATEWAY,
            "Consent did not finish",
            "Try connecting again.",
            None,
        )
    }

    fn render_confirm_page(&self, nonce: &Self::Nonce, binder: Option<&str>) -> PageOutcome {
        let Some(team) = self.0.mcp.team.as_ref() else {
            return PageOutcome::keep(not_here("Nothing to confirm"));
        };
        match team.arrive(nonce, binder) {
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
                let form = confirm_form(
                    "/oauth/confirm",
                    &nonce.text(),
                    &confirm.text(),
                    "Use this account",
                );
                let body = format!(
                    "<p>{account}</p><p>Connector <strong>{}</strong> at <strong>{}</strong> will use this account for every team chat that attaches it. Confirm only if you started this from Nessa yourself.</p>{form}",
                    escape(&connector),
                    escape(&host_of(&resource)),
                );
                PageOutcome::keep(page(StatusCode::OK, "Confirm the account", "", Some(&body)))
            }
            Arrival::Exchanging => {
                let mut response = page(
                    StatusCode::OK,
                    "Finishing consent",
                    "This page refreshes in a moment.",
                    None,
                );
                response
                    .headers_mut()
                    .insert(header::REFRESH, HeaderValue::from_static("1"));
                PageOutcome::keep(response)
            }
            Arrival::Failed => PageOutcome::end(page(
                StatusCode::OK,
                "Consent did not finish",
                "The provider refused or the code could not be exchanged. Nothing was kept.",
                None,
            )),
            Arrival::Refused => PageOutcome::end(page(
                StatusCode::FORBIDDEN,
                "This consent belongs to another browser",
                "Only the browser that opened the consent link can finish it. Nothing was kept, and the attempt has ended.",
                None,
            )),
            Arrival::NoSuchAttempt => PageOutcome::keep(refused(CallbackRefusal::NoSuchAttempt)),
            Arrival::Unnamed => PageOutcome::end(page(
                StatusCode::OK,
                "Consent did not finish",
                "The provider did not say which account signed in, so Nessa cannot keep it. Nothing was kept.",
                None,
            )),
            Arrival::Unavailable => PageOutcome::keep(unavailable()),
        }
    }

    async fn submit_confirm(
        &self,
        nonce: &Self::Nonce,
        binder: Option<&str>,
        confirm: &str,
        action: ConfirmAction,
    ) -> PageOutcome {
        let Some(team) = self.0.mcp.team.as_ref() else {
            return PageOutcome::keep(not_here("Nothing to confirm"));
        };
        let Some(binder) = binder else {
            return PageOutcome::keep(refused(CallbackRefusal::NoSuchAttempt));
        };
        if action == ConfirmAction::Cancel {
            if !team.cancel(nonce, binder) {
                return PageOutcome::keep(refused(CallbackRefusal::NoSuchAttempt));
            }
            return PageOutcome::end(page(
                StatusCode::OK,
                "Cancelled",
                "Nothing was kept. You can close this tab.",
                None,
            ));
        }
        match team.confirm(nonce, binder, confirm).await {
            ConfirmAnswer::Stored { .. } => PageOutcome::end(page(
                StatusCode::OK,
                "Connected",
                "Team chats that attach this connector can use it now. You can close this tab.",
                None,
            )),
            ConfirmAnswer::NoSuchAttempt => {
                PageOutcome::keep(refused(CallbackRefusal::NoSuchAttempt))
            }
            ConfirmAnswer::StoreUnavailable => PageOutcome::end(page(
                StatusCode::SERVICE_UNAVAILABLE,
                "Not saved",
                "The credential store could not be written. Connect again.",
                None,
            )),
        }
    }
}

fn not_here(title: &str) -> Response {
    page(
        StatusCode::NOT_FOUND,
        title,
        "Team connectors are not set up on this gateway.",
        None,
    )
}

fn unusable_consent_url() -> Response {
    page(
        StatusCode::BAD_GATEWAY,
        "Consent could not start",
        "The provider's consent address is not usable.",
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
        CallbackRefusal::UnknownDeployment => (
            StatusCode::NOT_FOUND,
            "Unknown gateway",
            "This consent was started on another gateway.",
        ),
        CallbackRefusal::NoSuchAttempt | CallbackRefusal::Superseded => (
            StatusCode::NOT_FOUND,
            "This consent has ended",
            "It was finished, replaced by a newer one, or opened in another browser. Connect again from Nessa.",
        ),
        CallbackRefusal::Expired => (
            StatusCode::GONE,
            "This consent expired",
            "Connect again from Nessa.",
        ),
        CallbackRefusal::LeaderUnreachable => (
            StatusCode::SERVICE_UNAVAILABLE,
            "Try again",
            "The gateway that started this consent cannot be reached right now.",
        ),
        CallbackRefusal::OtherBrowser => (
            StatusCode::FORBIDDEN,
            "This consent belongs to another browser",
            "Only the browser that pressed Continue can finish it. Nothing was kept, and the attempt has ended.",
        ),
    };
    page(status, title, text, None)
}
