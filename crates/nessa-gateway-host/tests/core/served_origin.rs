use axum::body::Body;
use axum::http::{header, Request, StatusCode};
use axum::routing::get;
use axum::Router;
use nessa_browser_sessions::served_origin::{PublicOrigin, ServedOrigin};
use std::collections::{HashMap, HashSet};
use tower::ServiceExt;

const PUBLIC: &str = "https://team.test";

const HOSTS: [Option<&str>; 13] = [
    Some("team.test."),
    None,
    Some("127.0.0.1"),
    Some("127.0.0.1:7420"),
    Some("[::1]:7420"),
    Some("localhost:7420"),
    Some("team.test"),
    Some("TEAM.test"),
    Some("team.test:8443"),
    Some("evil.test"),
    Some("team.test.evil.test"),
    Some("team.fly.dev"),
    Some("team.test:443"),
];

#[tokio::test]
async fn p8_the_host_pin_answers_421_on_every_route_but_health() {
    let served = ServedOrigin::Public(PublicOrigin::parse(PUBLIC).unwrap());
    let router = Router::new()
        .route("/health", get(|| async { "ok" }))
        .route("/connection", get(|| async { "ok" }))
        .route("/", get(|| async { "ok" }))
        .route("/browser/session", get(|| async { "ok" }))
        .layer(axum::middleware::from_fn_with_state(
            served,
            nessa_gateway::server::entrypoint::origin::pin_host,
        ));
    for path in [
        "/health",
        "/connection",
        "/",
        "/browser/session",
        "/missing",
    ] {
        for host in HOSTS {
            let mut request = Request::get(path);
            if let Some(host) = host {
                request = request.header(header::HOST, host);
            }
            let status = router
                .clone()
                .oneshot(request.body(Body::empty()).unwrap())
                .await
                .unwrap()
                .status();
            let pinned = host.is_some_and(|host| host.eq_ignore_ascii_case("team.test"));
            let expected = if !(pinned || path == "/health") {
                StatusCode::MISDIRECTED_REQUEST
            } else if path == "/missing" {
                StatusCode::NOT_FOUND
            } else {
                StatusCode::OK
            };
            assert_eq!(status, expected, "{path} {host:?}");
        }
    }
}

#[test]
fn p10_a_non_loopback_bind_needs_a_public_origin() {
    use crate::env::{Environment, MockEnv, HOST};
    for host in ["0.0.0.0", "::", "10.0.0.5"] {
        assert!(Environment::load(&MockEnv::new().set(HOST, host)).is_err());
        let config = Environment::load(
            &MockEnv::new()
                .set(HOST, host)
                .set("NESSA_PUBLIC_ORIGIN", PUBLIC),
        )
        .unwrap();
        assert_eq!(
            config.public_origin().map(PublicOrigin::as_str),
            Some(PUBLIC)
        );
        assert_eq!(
            config.served_origin(),
            ServedOrigin::Public(PublicOrigin::parse(PUBLIC).unwrap())
        );
    }
    let loopback = Environment::load(&MockEnv::new()).unwrap();
    assert_eq!(loopback.served_origin(), ServedOrigin::Loopback);
    assert!(Environment::load(
        &MockEnv::new()
            .set(HOST, "0.0.0.0")
            .set("NESSA_PUBLIC_ORIGIN", "https://team.test/"),
    )
    .is_err());
}

struct NoAssets;

impl nessa_gateway::web_app::application::AssetFiles for NoAssets {
    fn read<'a>(&'a self, _: &'a str) -> nessa_auth::application::ports::PortFuture<'a, Vec<u8>> {
        Box::pin(async { Err(nessa_auth::application::ports::AccessError::Unavailable) })
    }
}

#[tokio::test]
async fn p11_the_window_answers_the_sign_in_return_on_the_public_origin() {
    let origin = PublicOrigin::parse(PUBLIC).unwrap();
    assert_eq!(origin.window_return(), "https://team.test/?gateway");
    let page = nessa_gateway::web_app::application::Page::new(b"<html></html>".to_vec()).unwrap();
    let app = nessa_gateway::web_app::application::WebApp::new(
        HashMap::from([("desktop.html".to_owned(), page)]),
        HashSet::new(),
        Box::new(NoAssets),
    )
    .unwrap()
    .with_served(ServedOrigin::Public(origin));
    let router = nessa_gateway::web_app::entrypoint::router(std::sync::Arc::new(app));
    let answer = |path: &'static str, host: &'static str| {
        let router = router.clone();
        async move {
            router
                .oneshot(
                    Request::get(path)
                        .header(header::HOST, host)
                        .body(Body::empty())
                        .unwrap(),
                )
                .await
                .unwrap()
        }
    };
    let window = answer("/?gateway&code=abc&state=xyz", "team.test").await;
    assert_eq!(window.status(), StatusCode::OK);
    let policy = window.headers()[header::CONTENT_SECURITY_POLICY]
        .to_str()
        .unwrap();
    assert!(policy.contains("connect-src 'self' wss://team.test blob:"));
    assert!(!policy.contains("ws://"));
    assert_eq!(
        window.headers()[header::STRICT_TRANSPORT_SECURITY],
        "max-age=31536000"
    );
    let bare = answer("/", "team.test").await;
    assert_eq!(bare.status(), StatusCode::SEE_OTHER);
    assert_eq!(bare.headers()[header::LOCATION], "/?gateway");
    assert_eq!(
        answer("/?gateway", "127.0.0.1:7420").await.status(),
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        answer("/?gateway", "localhost:7420").await.status(),
        StatusCode::FORBIDDEN
    );
}
