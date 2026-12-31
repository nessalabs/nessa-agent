use nessa_contract_desk::shapes::LocalPageMethod;

use super::*;

fn asked() -> LocalPagesRequestParams {
    LocalPagesRequestParams {
        request_id: "ask-1".into(),
        project_id: "default".into(),
        port: 5173,
        method: LocalPageMethod::POST,
        path: "/src/main.ts?t=1".into(),
        headers: Vec::new(),
        body: Some(STANDARD.encode("hi")),
    }
}

fn header(name: &str, value: &str) -> LocalPageHeader {
    LocalPageHeader {
        name: name.into(),
        value: value.into(),
    }
}

#[test]
fn a_request_is_read_as_it_was_asked() {
    let request = PageRequest::read(LocalPagesRequestParams {
        headers: vec![
            header("Cookie", "a=1"),
            header("cookie", "b=2"),
            header("X-Name", "Zo\u{eb}"),
        ],
        ..asked()
    })
    .unwrap();
    assert_eq!(request.port(), 5173);
    assert_eq!(request.method(), Method::POST);
    assert_eq!(request.path().as_str(), "/src/main.ts?t=1");
    let cookies: Vec<_> = request.headers().get_all("cookie").iter().collect();
    assert_eq!(cookies, ["a=1", "b=2"]);
    assert_eq!(request.headers()["x-name"].as_bytes(), b"Zo\xeb");
    assert!(request.left_out().is_empty());
    assert_eq!(request.into_body(), b"hi");
}

#[test]
fn the_gateway_says_the_host_and_asks_for_the_page_unpacked() {
    let request = PageRequest::read(LocalPagesRequestParams {
        headers: vec![
            header("Host", "10.0.0.7:7420"),
            header("Accept-Encoding", "br"),
            header("Content-Length", "9000"),
            header("Expect", "100-continue"),
        ],
        ..asked()
    })
    .unwrap();
    let headers = request.headers();
    assert_eq!(headers["host"], "localhost:5173");
    assert_eq!(headers["accept-encoding"], "identity");
    assert_eq!(headers.len(), 2);
    let left_out = ["accept-encoding", "content-length", "expect", "host"];
    let mut told = request.left_out().to_vec();
    told.sort();
    assert_eq!(told, left_out);
}

#[test]
fn headers_that_concern_one_connection_stay_behind() {
    let mut headers: Vec<_> = OF_ONE_CONNECTION
        .iter()
        .filter(|name| **name != "connection")
        .map(|name| header(name, "x"))
        .collect();
    headers.push(header("Connection", "close, X-Mine"));
    headers.push(header("x-mine", "1"));
    headers.push(header("x-theirs", "1"));
    let request = PageRequest::read(LocalPagesRequestParams { headers, ..asked() }).unwrap();
    let mut left: Vec<_> = request.headers().keys().map(HeaderName::as_str).collect();
    left.sort_unstable();
    assert_eq!(left, ["accept-encoding", "host", "x-theirs"]);
}

#[test]
fn what_is_no_request_is_not_read() {
    let not_read = |asked| assert_eq!(PageRequest::read(asked), None);
    for port in [0, 65_536, u64::MAX] {
        not_read(LocalPagesRequestParams { port, ..asked() });
    }
    let long = format!("/{}", "a".repeat(LONGEST_PATH));
    for path in [
        "",
        "src",
        "http://example.com/",
        "@example.com/",
        "/a b",
        &long,
    ] {
        let path = path.to_owned();
        not_read(LocalPagesRequestParams { path, ..asked() });
    }
    for (name, value) in [
        ("a b", "1"),
        ("", "1"),
        ("a", "1\r\nb: 2"),
        ("a", "\u{4e16}"),
    ] {
        let headers = vec![header(name, value)];
        not_read(LocalPagesRequestParams { headers, ..asked() });
    }
    let many = || (0..=MOST_HEADERS).map(|_| header("a", "1")).collect();
    not_read(LocalPagesRequestParams {
        headers: many(),
        ..asked()
    });
    for body in ["?".to_owned(), STANDARD.encode(vec![0; LONGEST_SENT + 1])] {
        let body = Some(body);
        not_read(LocalPagesRequestParams { body, ..asked() });
    }
}

#[test]
fn the_longest_request_is_read() {
    let request = PageRequest::read(LocalPagesRequestParams {
        path: format!("/{}", "a".repeat(LONGEST_PATH - 1)),
        headers: (0..MOST_HEADERS).map(|_| header("a", "1")).collect(),
        body: Some(STANDARD.encode(vec![0; LONGEST_SENT])),
        ..asked()
    });
    assert_eq!(request.unwrap().into_body().len(), LONGEST_SENT);
}

#[test]
fn a_path_that_looks_like_an_address_is_still_a_path() {
    for path in ["//example.com/a", "/../../etc/passwd", "/@example.com"] {
        let path = path.to_owned();
        let request = PageRequest::read(LocalPagesRequestParams {
            path: path.clone(),
            ..asked()
        });
        assert_eq!(request.unwrap().path().as_str(), path);
    }
}

#[test]
fn the_limits_are_the_ones_the_contract_tells() {
    let schema = include_str!("../../../../protocol/product/areas/desk/schema.json");
    let schema: serde_json::Value = serde_json::from_str(schema).unwrap();
    let told = &schema["$defs"]["LocalPagesRequestParams"]["properties"];
    assert_eq!(told["path"]["maxLength"], LONGEST_PATH);
    assert_eq!(told["headers"]["maxItems"], MOST_HEADERS);
    let longest_text = STANDARD.encode(vec![0; LONGEST_SENT]).len();
    assert_eq!(told["body"]["maxLength"], longest_text);
}
