use crate::agents::entrypoint::http as agents_handler;
use crate::attachments::http as attachments_handler;
use crate::browser_session::entrypoint as browser;
use crate::core::served_origin::BearerOrigin;
use crate::health::entrypoint::handler as health_handler;
use crate::mcp_servers::entrypoint::consent;
use crate::mcp_servers::entrypoint::github_app;
use crate::mcp_servers::entrypoint::http as mcp_resources_handler;
use crate::product::request_runs::of_http;
use axum::extract::ws::WebSocketUpgrade;
use axum::extract::State;
use axum::http::{header, HeaderMap, StatusCode};
use axum::middleware;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post, put, Router};
use nessa_protocol::protocol::MAX_PAYLOAD_BYTES;

/// Every RPC path uses the same mandatory authentication and authorization flow.
/// The HTTP probe reports liveness only and exposes no product state.
pub fn router(product: crate::product::ProductRouteState) -> Router {
    let in_a_run = |name: &'static str| {
        let runs = product.runs.clone();
        middleware::from_fn(move |request, next| of_http(runs.clone(), name, request, next))
    };
    Router::new()
        .route("/health", get(health_handler::handle_http_health))
        // Asked while Nessa is being set up, when there is no session yet and
        // nothing to authenticate with. Discloses which agents could start
        // here and nothing else — no paths, no accounts, never a credential.
        .route(
            "/onboarding/agents",
            get(agents_handler::handle_http_agents),
        )
        .route(
            "/onboarding/described",
            get(agents_handler::handle_http_described),
        )
        .route("/preview/{channel}", get(crate::product::preview::upgrade))
        .route("/session", get(product_upgrade))
        .route("/guest/{key}/session", get(guest_upgrade))
        .route(
            "/visitor/session",
            get(crate::product::visitor::visitor_session_upgrade),
        )
        .route("/.well-known/nessa-identity", get(identity_discovery))
        .route("/browser/login", post(browser::login))
        .route("/browser/claim", post(browser::claim))
        .route("/browser/check", post(browser::check))
        .route("/browser/logout", post(browser::logout))
        .route("/browser/session", get(browser_upgrade))
        .route(
            "/oauth/start/{token}",
            get(consent::start_page)
                .post(consent::start)
                .layer(in_a_run("oauth.start")),
        )
        .route(
            "/oauth/callback",
            get(consent::callback).layer(in_a_run("oauth.callback")),
        )
        .route(
            "/oauth/confirm",
            get(consent::confirm_page)
                .post(consent::confirm_submit)
                .layer(in_a_run("oauth.confirm")),
        )
        .route(
            "/github-app/start/{token}",
            get(github_app::start_page)
                .post(github_app::start)
                .layer(in_a_run("github_app.start")),
        )
        .route(
            "/github-app/callback",
            get(github_app::callback).layer(in_a_run("github_app.callback")),
        )
        .route(
            "/github-app/confirm",
            get(github_app::confirm_page)
                .post(github_app::confirm_submit)
                .layer(in_a_run("github_app.confirm")),
        )
        .layer(axum::extract::DefaultBodyLimit::max(20 * 1024))
        // Added after the limit above so that limit does not apply to it. An
        // upload is bounded by its ticket instead: the body is streamed, and
        // abandoned as soon as it runs past the size the ticket was issued for.
        .route(
            "/attachments",
            put(attachments_handler::handle_upload)
                .options(attachments_handler::handle_preflight)
                .layer(axum::extract::DefaultBodyLimit::disable())
                .layer(in_a_run("attachment.upload")),
        )
        // A GET has no body to bound; the route reads only its ticket header.
        .route(
            "/mcp-resources",
            get(mcp_resources_handler::handle_resource)
                .head(mcp_resources_handler::handle_head)
                .options(mcp_resources_handler::handle_preflight),
        )
        .with_state(product)
}

/// Readable from any page: a desktop app's window and a browser window on
/// another origin both ask before they can sign in. The answer names no
/// person and no secret, and no cookie is read or sent with it.
async fn identity_discovery(State(state): State<crate::product::ProductRouteState>) -> Response {
    use nessa_protocol::product::generated::{AuthorizeParameter, IdentityProviderDiscovery};
    const ANY_ORIGIN: (header::HeaderName, &str) = (header::ACCESS_CONTROL_ALLOW_ORIGIN, "*");
    let Some(descriptor) = &state.browser.hosted_sign_in else {
        return ([ANY_ORIGIN], StatusCode::NOT_FOUND).into_response();
    };
    let parameters: Vec<AuthorizeParameter> = descriptor
        .authorize_parameters
        .iter()
        .map(|(name, value)| AuthorizeParameter {
            name: name.clone(),
            value: value.clone(),
        })
        .collect();
    let body = IdentityProviderDiscovery {
        issuer: descriptor.issuer.clone(),
        client_id: descriptor.client_id.clone(),
        audience: descriptor.audience.clone(),
        scopes: descriptor.scopes.clone(),
        authorize_parameters: (!parameters.is_empty()).then_some(parameters),
        presented_token: match descriptor.presented_token {
            nessa_auth::application::identity_verifier::PresentedToken::IdToken => "id_token",
            nessa_auth::application::identity_verifier::PresentedToken::AccessToken => {
                "access_token"
            }
        }
        .to_owned(),
    };
    (
        [(header::CACHE_CONTROL, "no-store"), ANY_ORIGIN],
        axum::Json(body),
    )
        .into_response()
}

async fn product_upgrade(
    ws: WebSocketUpgrade,
    headers: HeaderMap,
    State(state): State<crate::product::ProductRouteState>,
) -> Response {
    if state.browser.served.bearer(&headers) == BearerOrigin::Refused {
        return StatusCode::FORBIDDEN.into_response();
    }
    ws.max_message_size(MAX_PAYLOAD_BYTES as usize)
        .max_frame_size(MAX_PAYLOAD_BYTES as usize)
        .on_upgrade(move |socket| crate::product::handle_socket(socket, state))
        .into_response()
}

async fn guest_upgrade(
    ws: WebSocketUpgrade,
    headers: HeaderMap,
    axum::extract::Path(key): axum::extract::Path<String>,
    State(state): State<crate::product::ProductRouteState>,
) -> Response {
    if state.browser.served.bearer(&headers) == BearerOrigin::Refused {
        return StatusCode::FORBIDDEN.into_response();
    }
    let Some(gateway) = nessa_auth::domain::pairing::DeviceKey::from_hex(&key) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    ws.max_message_size(MAX_PAYLOAD_BYTES as usize)
        .max_frame_size(MAX_PAYLOAD_BYTES as usize)
        .on_upgrade(move |socket| crate::product::serve_bridge(socket, state, gateway))
        .into_response()
}

async fn browser_upgrade(
    ws: WebSocketUpgrade,
    headers: HeaderMap,
    State(mut state): State<crate::product::ProductRouteState>,
) -> Response {
    let Some(page) = state.browser.served.page_origin(&headers) else {
        return StatusCode::FORBIDDEN.into_response();
    };
    let session = match (&state.browser.sessions, page.cookie(&headers)) {
        (Some(store), Some(id)) => match nessa_timer::clock::timeout(
            state.settings.handshake_timeout(),
            crate::browser_session::application::ReadBrowserSession {
                store: store.as_ref(),
            }
            .execute(id, state.clock.unix_seconds()),
        )
        .await
        {
            Ok(Ok(session)) => session,
            Ok(Err(_)) | Err(_) => return StatusCode::SERVICE_UNAVAILABLE.into_response(),
        },
        _ => None,
    };
    let Some(session) = session else {
        return StatusCode::UNAUTHORIZED.into_response();
    };
    if page.as_str() != session.origin() {
        return StatusCode::FORBIDDEN.into_response();
    }
    state.browser.session_id = page.cookie(&headers).map(str::to_owned);
    state.browser.session_origin = Some(page.as_str().to_owned());
    ws.max_message_size(MAX_PAYLOAD_BYTES as usize)
        .max_frame_size(MAX_PAYLOAD_BYTES as usize)
        .on_upgrade(move |socket| crate::product::handle_socket(socket, state))
        .into_response()
}
