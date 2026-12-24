use super::*;
use axum::body::Body;
use axum::http::{Request, StatusCode};
use axum::routing::get;
use axum::Router;
use std::collections::{HashMap, HashSet};
use tower::ServiceExt;

const PUBLIC: &str = "https://team.test";
const PUBLIC_PORT: &str = "https://team.test:8443";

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

const ORIGINS: [Option<&str>; 16] = [
    Some("https://team.test."),
    None,
    Some("null"),
    Some(PUBLIC),
    Some(PUBLIC_PORT),
    Some("https://TEAM.test"),
    Some("http://team.test"),
    Some("https://team.test/"),
    Some("https://evil.test"),
    Some("tauri://localhost"),
    Some("http://127.0.0.1:7420"),
    Some("https://127.0.0.1:7420"),
    Some("http://localhost:5173"),
    Some("http://[::1]:7420"),
    Some("http://localhost:80@evil.test"),
    Some("https://team.test:8443/"),
];

const BROWSER: [Option<&str>; 3] = [None, Some("1"), Some("0")];

const FORWARDED: [(&str, &str); 4] = [
    ("x-forwarded-host", "team.test"),
    ("x-forwarded-proto", "https"),
    ("x-forwarded-for", "127.0.0.1"),
    ("forwarded", "host=team.test;proto=https;for=127.0.0.1"),
];

fn configs() -> [ServedOrigin; 3] {
    [
        ServedOrigin::Loopback,
        ServedOrigin::Public(PublicOrigin::parse(PUBLIC).unwrap()),
        ServedOrigin::Public(PublicOrigin::parse(PUBLIC_PORT).unwrap()),
    ]
}

struct Case {
    host: Option<&'static str>,
    origin: Option<&'static str>,
    browser: Option<&'static str>,
    forwarded: usize,
}

impl Case {
    fn headers(&self) -> HeaderMap {
        let mut headers = HeaderMap::new();
        if let Some(host) = self.host {
            headers.insert(header::HOST, host.parse().unwrap());
        }
        if let Some(origin) = self.origin {
            headers.insert(header::ORIGIN, origin.parse().unwrap());
        }
        if let Some(browser) = self.browser {
            headers.insert("x-nessa-browser", browser.parse().unwrap());
        }
        for (bit, (name, value)) in FORWARDED.iter().enumerate() {
            if self.forwarded & (1 << bit) != 0 {
                headers.insert(*name, value.parse().unwrap());
            }
        }
        headers
    }
}

fn cases() -> impl Iterator<Item = Case> {
    HOSTS.into_iter().flat_map(|host| {
        ORIGINS.into_iter().flat_map(move |origin| {
            BROWSER.into_iter().flat_map(move |browser| {
                (0..1 << FORWARDED.len()).map(move |forwarded| Case {
                    host,
                    origin,
                    browser,
                    forwarded,
                })
            })
        })
    })
}

#[derive(Debug, PartialEq)]
struct Decision {
    host: bool,
    page_host: Option<String>,
    page: Option<PageOrigin>,
    bearer: BearerOrigin,
    socket: Option<String>,
}

fn decide(served: &ServedOrigin, headers: &HeaderMap) -> Decision {
    let page_host = served.page_host(headers).map(str::to_owned);
    Decision {
        host: served.admits_host(headers),
        socket: page_host.as_deref().map(|host| served.socket_source(host)),
        page_host,
        page: served.page_origin(headers),
        bearer: served.bearer(headers),
    }
}

fn public(served: &ServedOrigin) -> Option<&PublicOrigin> {
    match served {
        ServedOrigin::Public(origin) => Some(origin),
        ServedOrigin::Loopback => None,
    }
}

fn names_public(origin: &PublicOrigin, host: Option<&str>) -> bool {
    host.is_some_and(|host| host.to_ascii_lowercase() == origin.authority())
}

mod before {
    use axum::http::{header, HeaderMap, HeaderValue};

    pub fn is_trusted_origin_value(origin: &str) -> bool {
        if origin == "tauri://localhost" {
            return true;
        }
        origin
            .strip_prefix("http://")
            .or_else(|| origin.strip_prefix("https://"))
            .and_then(loopback_authority)
            .is_some()
    }

    pub fn loopback_authority(authority: &str) -> Option<Option<u16>> {
        authority_on(&["127.0.0.1", "localhost", "[::1]"], authority)
    }

    pub fn numeric_loopback_authority(authority: &str) -> Option<Option<u16>> {
        authority_on(&["127.0.0.1", "[::1]"], authority)
    }

    fn authority_on(hosts: &[&str], authority: &str) -> Option<Option<u16>> {
        hosts.iter().find_map(|host| {
            if authority == *host {
                return Some(None);
            }
            let port = authority.strip_prefix(host)?.strip_prefix(':')?;
            if port.is_empty() || !port.bytes().all(|byte| byte.is_ascii_digit()) {
                return None;
            }
            port.parse::<u16>().ok().map(Some)
        })
    }

    pub fn page_origin(headers: &HeaderMap) -> Option<(String, String)> {
        let origin = headers.get(header::ORIGIN)?.to_str().ok()?;
        let host = headers.get(header::HOST)?.to_str().ok()?;
        let (scheme, authority) = origin.split_once("://")?;
        if authority != host {
            return None;
        }
        let port = numeric_loopback_authority(host)?;
        let cookie = match scheme {
            "http" => format!(
                "nessa-local-session-{}=v; Path=/; HttpOnly; SameSite=Strict; Max-Age=1",
                port.unwrap_or(80)
            ),
            "https" => {
                "__Host-nessa-session=v; Path=/; HttpOnly; Secure; SameSite=Strict; Max-Age=1"
                    .to_owned()
            }
            _ => return None,
        };
        Some((origin.to_owned(), cookie))
    }

    pub fn loopback_host(headers: &HeaderMap) -> bool {
        headers
            .get(header::HOST)
            .and_then(|host| host.to_str().ok())
            .and_then(numeric_loopback_authority)
            .is_some()
    }

    pub fn bearer(headers: &HeaderMap) -> Option<Option<HeaderValue>> {
        let Some(origin) = headers.get(header::ORIGIN) else {
            return Some(None);
        };
        origin
            .to_str()
            .ok()
            .filter(|value| is_trusted_origin_value(value))
            .map(|_| Some(origin.clone()))
    }
}

#[test]
fn p1_public_cookie_routes_admit_only_the_configured_page() {
    for served in configs() {
        let Some(origin) = public(&served) else {
            continue;
        };
        for case in cases() {
            let headers = case.headers();
            let page = served.page_origin(&headers);
            let expected = names_public(origin, case.host) && case.origin == Some(origin.as_str());
            assert_eq!(
                page.is_some(),
                expected,
                "{:?} {:?}",
                case.host,
                case.origin
            );
            if let Some(page) = page {
                assert_eq!(page.as_str(), origin.as_str());
            }
        }
    }
}

#[test]
fn p2_public_answers_no_page_to_a_loopback_host() {
    for served in configs() {
        if public(&served).is_none() {
            continue;
        }
        for case in cases() {
            let loopback = case
                .host
                .is_some_and(|host| before::loopback_authority(host).is_some());
            if !loopback {
                continue;
            }
            let headers = case.headers();
            assert_eq!(served.page_host(&headers), None);
            assert_eq!(served.page_origin(&headers), None);
            assert!(!served.admits_host(&headers));
        }
    }
}

#[test]
fn p3_loopback_decides_as_the_old_predicates_did() {
    let served = ServedOrigin::Loopback;
    for case in cases() {
        let headers = case.headers();
        assert!(served.admits_host(&headers));
        assert_eq!(
            served.page_host(&headers).is_some(),
            before::loopback_host(&headers)
        );
        assert_eq!(
            served
                .page_origin(&headers)
                .map(|page| (page.as_str().to_owned(), page.set_cookie("v", 1))),
            before::page_origin(&headers),
            "{:?} {:?}",
            case.host,
            case.origin
        );
        let bearer = match served.bearer(&headers) {
            BearerOrigin::Native => Some(None),
            BearerOrigin::Cross(origin) => Some(Some(origin)),
            BearerOrigin::Refused => None,
        };
        assert_eq!(bearer, before::bearer(&headers));
        if let Some(origin) = case.origin {
            if let Some(origin) = BrowserSessionOrigin::new(origin.to_owned()) {
                assert_eq!(
                    served.admits_session_origin(&origin),
                    before::is_trusted_origin_value(origin.as_str())
                );
            }
        }
    }
}

#[test]
fn p4_forwarded_headers_never_change_a_decision() {
    for served in configs() {
        for case in cases() {
            let bare = Case {
                forwarded: 0,
                ..case
            };
            assert_eq!(
                decide(&served, &case.headers()),
                decide(&served, &bare.headers())
            );
        }
    }
}

#[test]
fn p5_public_cookie_is_a_host_prefixed_secure_cookie() {
    for served in configs() {
        let Some(origin) = public(&served) else {
            continue;
        };
        let mut headers = HeaderMap::new();
        headers.insert(header::HOST, origin.authority().parse().unwrap());
        headers.insert(header::ORIGIN, origin.as_str().parse().unwrap());
        let cookie = served.page_origin(&headers).unwrap().set_cookie("v", 60);
        assert!(cookie.starts_with("__Host-nessa-session=v; "));
        assert!(cookie.contains("; Secure"));
        assert!(cookie.contains("; Path=/"));
        assert!(!cookie.to_ascii_lowercase().contains("domain"));
    }
}

#[test]
fn p6_socket_source_is_wss_in_public_and_ws_in_loopback() {
    for served in configs() {
        for case in cases() {
            let Some(socket) = decide(&served, &case.headers()).socket else {
                continue;
            };
            match &served {
                ServedOrigin::Public(origin) => {
                    assert_eq!(socket, format!("wss://{}", origin.authority()));
                }
                ServedOrigin::Loopback => {
                    assert_eq!(socket, format!("ws://{}", case.host.unwrap()));
                }
            }
            assert!(!(socket.contains("ws://") && socket.contains("wss://")));
        }
    }
}

#[test]
fn p7_a_session_is_admitted_only_on_the_origin_its_page_has() {
    for served in configs() {
        for case in cases() {
            let headers = case.headers();
            if let Some(page) = served.page_origin(&headers) {
                let origin = BrowserSessionOrigin::new(page.as_str().to_owned()).unwrap();
                assert!(served.admits_session_origin(&origin));
            }
            let Some(origin) = case
                .origin
                .and_then(|origin| BrowserSessionOrigin::new(origin.to_owned()))
            else {
                continue;
            };
            if let Some(public) = public(&served) {
                assert_eq!(
                    served.admits_session_origin(&origin),
                    origin.as_str() == public.as_str()
                );
            }
        }
    }
}

#[test]
fn p8_public_refuses_every_other_host() {
    for served in configs() {
        let Some(origin) = public(&served) else {
            continue;
        };
        for case in cases() {
            assert_eq!(
                served.admits_host(&case.headers()),
                names_public(origin, case.host),
                "{:?}",
                case.host
            );
        }
    }
}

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
            crate::server::entrypoint::origin::pin_host,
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
fn p9_parse_accepts_exactly_canonical_https_origins() {
    for accepted in [
        "https://team.example.com",
        "https://team.example.com:8443",
        "https://xn--bcher-kva.example",
        "https://a.b",
    ] {
        let origin = PublicOrigin::parse(accepted).unwrap();
        assert_eq!(origin.as_str(), accepted);
    }
    for (refused, reason) in [
        ("https://team.example.com/", PublicOriginError::NotCanonical),
        ("https://Team.example.com", PublicOriginError::NotCanonical),
        (
            "https://team.example.com:443",
            PublicOriginError::NotCanonical,
        ),
        ("https://bücher.example", PublicOriginError::NotCanonical),
        (
            "https://user@team.example.com",
            PublicOriginError::HasUserinfo,
        ),
        (
            "https://u:p@team.example.com",
            PublicOriginError::HasUserinfo,
        ),
        ("https://10.0.0.1", PublicOriginError::AddressHost),
        ("https://[::1]", PublicOriginError::AddressHost),
        ("https://localhost", PublicOriginError::AddressHost),
        ("https://app.localhost", PublicOriginError::AddressHost),
        ("https://localhost.", PublicOriginError::AddressHost),
        ("https://app.localhost.", PublicOriginError::AddressHost),
        ("http://team.example.com", PublicOriginError::NotHttps),
        ("wss://team.example.com", PublicOriginError::NotHttps),
        ("https://team.example.com/app", PublicOriginError::HasPath),
        ("https://team.example.com?x", PublicOriginError::HasPath),
        ("https://team.example.com#x", PublicOriginError::HasPath),
        ("team.example.com", PublicOriginError::Unparseable),
        ("", PublicOriginError::Unparseable),
    ] {
        assert_eq!(PublicOrigin::parse(refused), Err(reason), "{refused}");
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

impl crate::web_app::application::AssetFiles for NoAssets {
    fn read<'a>(&'a self, _: &'a str) -> nessa_auth::application::ports::PortFuture<'a, Vec<u8>> {
        Box::pin(async { Err(nessa_auth::application::ports::AccessError::Unavailable) })
    }
}

#[tokio::test]
async fn p11_the_window_answers_the_sign_in_return_on_the_public_origin() {
    let origin = PublicOrigin::parse(PUBLIC).unwrap();
    assert_eq!(origin.window_return(), "https://team.test/?gateway");
    let page = crate::web_app::application::Page::new(b"<html></html>".to_vec()).unwrap();
    let app = crate::web_app::application::WebApp::new(
        HashMap::from([("desktop.html".to_owned(), page)]),
        HashSet::new(),
        Box::new(NoAssets),
    )
    .unwrap()
    .with_served(ServedOrigin::Public(origin));
    let router = crate::web_app::entrypoint::router(std::sync::Arc::new(app));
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

#[test]
fn public_bearer_admits_native_local_and_the_configured_origin() {
    for served in configs() {
        let Some(origin) = public(&served) else {
            continue;
        };
        for case in cases() {
            let expected = match case.origin {
                None => BearerOrigin::Native,
                Some(value)
                    if value == origin.as_str() || before::is_trusted_origin_value(value) =>
                {
                    BearerOrigin::Cross(value.parse().unwrap())
                }
                Some(_) => BearerOrigin::Refused,
            };
            assert_eq!(served.bearer(&case.headers()), expected);
        }
    }
}

#[test]
fn loopback_origin_canonicalizes_and_refuses_invalid_inputs() {
    let ipv4 = LoopbackOrigin::parse("http://127.0.0.1:4566/").unwrap();
    assert_eq!(ipv4.as_str(), "http://127.0.0.1:4566");
    assert!(!ipv4.is_ipv6());

    let default_port = LoopbackOrigin::parse("http://127.0.0.1:80").unwrap();
    assert_eq!(default_port.as_str(), "http://127.0.0.1");
    assert!(!default_port.is_ipv6());

    let upper_host = LoopbackOrigin::parse("HTTPS://LOCALHOST:8443").unwrap();
    assert_eq!(upper_host.as_str(), "https://localhost:8443");
    assert!(!upper_host.is_ipv6());

    let ipv6 = LoopbackOrigin::parse("http://[::1]:4566").unwrap();
    assert_eq!(ipv6.as_str(), "http://[::1]:4566");
    assert!(ipv6.is_ipv6());

    for bad in [
        "",
        "http://127.0.0.1:0",
        "https://localhost:0",
        "http://[::1]:0",
        "http://localhost:",
        "http://127.0.0.2:4566",
        "http://[::2]:4566",
        "http://localhost.:4566",
        "https://example.com",
        "http://127.0.0.1:4566/path",
        "http://127.0.0.1:4566?query=1",
        "http://127.0.0.1:4566#frag",
        "http://user@127.0.0.1:4566",
        "http://:pass@127.0.0.1:4566",
        "http://@127.0.0.1:4566",
        "http://127.0.0.1:4566\\injected",
        "http://127.0.0.1:4566\r\n",
        "ws://127.0.0.1:4566",
    ] {
        assert_eq!(LoopbackOrigin::parse(bad), None, "{bad}");
    }
}
