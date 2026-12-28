use super::*;
use crate::web_app::application::{AssetFiles, Page};
use axum::body::{to_bytes, Body};
use axum::http::Request;
use nessa_auth::{application::ports::AccessError, application::ports::PortFuture};
use std::collections::{HashMap, HashSet};
use tower::ServiceExt;

struct Assets;

impl AssetFiles for Assets {
    fn read<'a>(&'a self, name: &'a str) -> PortFuture<'a, Vec<u8>> {
        Box::pin(async move {
            match name {
                "desktop-abc.js" => Ok(b"run()".to_vec()),
                "desktop-abc.js.br" => Ok(b"brotli".to_vec()),
                "desktop-abc.js.gz" => Ok(b"gzip".to_vec()),
                "lost.js" => Ok(b"plain".to_vec()),
                "archive.gz" => Ok(b"archive".to_vec()),
                _ => Err(AccessError::Unavailable),
            }
        })
    }
}

fn app() -> Router {
    let page = Page::new(
        b"<html><script type=\"module\" src=\"/assets/desktop-abc.js\"></script><script>boot()</script></html>"
            .to_vec(),
    )
    .unwrap();
    let output = Page::new(b"<html><script>show()</script></html>".to_vec()).unwrap();
    router(Arc::new(
        WebApp::new(
            HashMap::from([
                ("desktop.html".to_owned(), page),
                ("output.html".to_owned(), output),
            ]),
            HashSet::from(
                [
                    "desktop-abc.js",
                    "desktop-abc.js.br",
                    "desktop-abc.js.gz",
                    "gone.js",
                    "lost.js",
                    "lost.js.br",
                    "archive.gz",
                ]
                .map(str::to_owned),
            ),
            Box::new(Assets),
        )
        .unwrap(),
    ))
}

async fn get(path: &str, host: &str) -> Response {
    get_accepting(path, host, None).await
}

async fn get_accepting(path: &str, host: &str, accept: Option<&str>) -> Response {
    let mut request = Request::get(path).header(header::HOST, host);
    if let Some(accept) = accept {
        request = request.header(header::ACCEPT_ENCODING, accept);
    }
    app()
        .oneshot(request.body(Body::empty()).unwrap())
        .await
        .unwrap()
}

async fn asset_as(path: &str, accept: Option<&str>) -> (Option<String>, Vec<u8>) {
    let response = get_accepting(path, "127.0.0.1:51235", accept).await;
    assert_eq!(response.status(), StatusCode::OK, "{path} with {accept:?}");
    assert_eq!(response.headers()[header::VARY], "accept-encoding");
    assert_eq!(
        response.headers()[header::CACHE_CONTROL],
        "public, max-age=31536000, immutable"
    );
    let encoding = response
        .headers()
        .get(header::CONTENT_ENCODING)
        .map(|value| value.to_str().unwrap().to_owned());
    let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    (encoding, body.to_vec())
}

#[tokio::test]
async fn the_bare_address_sends_the_browser_to_the_gateway_window() {
    let response = get("/", "127.0.0.1:51235").await;
    assert_eq!(response.status(), StatusCode::SEE_OTHER);
    assert_eq!(response.headers()[header::LOCATION], "/?gateway");
    assert_eq!(response.headers()[header::CACHE_CONTROL], "no-store");
}

#[tokio::test]
async fn an_identity_providers_answer_on_the_window_address_is_served_the_window() {
    for path in ["/?gateway&code=c&state=s", "/?gateway=&code=c&state=s"] {
        let response = get(path, "127.0.0.1:51235").await;
        assert_eq!(response.status(), StatusCode::OK, "{path}");
    }
    let response = get("/?code=c&gateway", "127.0.0.1:51235").await;
    assert_eq!(response.status(), StatusCode::SEE_OTHER);
}

#[tokio::test]
async fn the_window_is_served_uncached_under_a_policy_naming_its_own_scripts() {
    let response = get("/?gateway", "127.0.0.1:51235").await;
    assert_eq!(response.status(), StatusCode::OK);
    let headers = response.headers().clone();
    assert_eq!(headers[header::CACHE_CONTROL], "no-store");
    assert_eq!(headers[header::CONTENT_TYPE], "text/html; charset=utf-8");
    let policy = headers[header::CONTENT_SECURITY_POLICY].to_str().unwrap();
    assert!(policy.contains("'sha256-"));
    assert!(policy.contains("ws://127.0.0.1:51235"));
    assert!(policy.contains("frame-ancestors 'none'"));
    assert!(to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap()
        .starts_with(b"<html>"));
}

#[tokio::test]
async fn hashed_assets_are_cached_for_good_and_typed_by_name() {
    let response = get("/assets/desktop-abc.js", "[::1]:51235").await;
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        response.headers()[header::CACHE_CONTROL],
        "public, max-age=31536000, immutable"
    );
    assert_eq!(
        response.headers()[header::CONTENT_TYPE],
        "text/javascript; charset=utf-8"
    );
    assert_eq!(
        response.headers()[header::X_CONTENT_TYPE_OPTIONS],
        "nosniff"
    );
}

#[tokio::test]
async fn only_names_the_bundle_listed_are_read() {
    for path in [
        "/assets/unknown.js",
        "/assets/..%2Fdesktop.html",
        "/assets/gone.js",
        "/assets/desktop-abc.js.br",
        "/assets/desktop-abc.js.gz",
        "/assets/lost.js.br",
        "/..%2Fsecret.html",
        "/index.html",
    ] {
        assert_eq!(
            get(path, "127.0.0.1:51235").await.status(),
            StatusCode::NOT_FOUND,
            "{path}"
        );
    }
}

#[tokio::test]
async fn a_page_or_asset_asked_for_by_another_name_is_refused() {
    for host in ["evil:51235", "192.168.1.2:51235", "127.0.0.1.evil.example"] {
        for path in ["/", "/?gateway", "/assets/desktop-abc.js"] {
            assert_eq!(
                get(path, host).await.status(),
                StatusCode::FORBIDDEN,
                "{path} at {host}"
            );
        }
    }
}

#[tokio::test]
async fn a_localhost_page_is_sent_to_the_same_port_on_127_0_0_1_and_its_assets_are_refused() {
    for (host, location) in [
        ("localhost:51235", "http://127.0.0.1:51235/?gateway"),
        ("localhost", "http://127.0.0.1/?gateway"),
    ] {
        for path in ["/", "/?gateway"] {
            let response = get(path, host).await;
            assert_eq!(response.status(), StatusCode::SEE_OTHER, "{path} at {host}");
            assert_eq!(response.headers()[header::LOCATION], location);
        }
    }
    assert_eq!(
        get("/assets/desktop-abc.js", "localhost:51235")
            .await
            .status(),
        StatusCode::FORBIDDEN
    );
}

#[tokio::test]
async fn every_page_the_build_made_is_served_under_its_own_policy() {
    let response = get("/output.html", "127.0.0.1:51235").await;
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(response.headers()[header::CACHE_CONTROL], "no-store");
    let policy = response.headers()[header::CONTENT_SECURITY_POLICY]
        .to_str()
        .unwrap()
        .to_owned();
    let window = get("/?gateway", "127.0.0.1:51235").await.headers()
        [header::CONTENT_SECURITY_POLICY]
        .to_str()
        .unwrap()
        .to_owned();
    assert!(policy.contains("'sha256-"));
    assert_ne!(policy, window);
    assert_eq!(
        get("/missing.html", "127.0.0.1:51235").await.status(),
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        get("/output.html", "evil:51235").await.status(),
        StatusCode::FORBIDDEN
    );
    assert!(WebApp::new(HashMap::new(), HashSet::new(), Box::new(Assets)).is_none());
}

#[tokio::test]
async fn an_asset_is_sent_in_the_smallest_coding_the_browser_accepts() {
    let brotli = (Some("br".to_owned()), b"brotli".to_vec());
    let gzip = (Some("gzip".to_owned()), b"gzip".to_vec());
    let plain = (None, b"run()".to_vec());
    for (accept, expected) in [
        (Some("gzip, deflate, br, zstd"), &brotli),
        (Some("BR;q=0.5, gzip;q=1.0"), &brotli),
        (Some("*"), &brotli),
        (Some("gzip"), &gzip),
        (Some("br;q=0, gzip"), &gzip),
        (Some("*;q=0.1, br;q=0"), &gzip),
        (Some("br;q=0, gzip;q=0.000"), &plain),
        (Some("identity"), &plain),
        (Some("*;q=0"), &plain),
        (Some(""), &plain),
        (None, &plain),
    ] {
        assert_eq!(
            &asset_as("/assets/desktop-abc.js", accept).await,
            expected,
            "{accept:?}"
        );
    }
}

#[tokio::test]
async fn a_copy_that_cannot_be_read_falls_back_to_the_plain_asset() {
    assert_eq!(
        asset_as("/assets/lost.js", Some("br, gzip")).await,
        (None, b"plain".to_vec())
    );
}

#[tokio::test]
async fn a_name_ending_in_a_coding_suffix_without_its_base_is_an_asset_of_its_own() {
    assert_eq!(
        asset_as("/assets/archive.gz", Some("br, gzip")).await,
        (None, b"archive".to_vec())
    );
}
