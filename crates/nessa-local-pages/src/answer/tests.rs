use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use http::HeaderValue;
use nessa_contract_desk::shapes::LocalPagesRequestResult;
use nessa_protocol::protocol::{OutgoingMessage, ResponseFrame, MAX_PAYLOAD_BYTES};

use super::*;

fn page(headers: HeaderMap, body: usize) -> Option<PageAnswer> {
    let body: Vec<u8> = (0..body).map(|at| at as u8).collect();
    PageAnswer::new(StatusCode::OK, headers, body.into(), false)
}

fn put_together(parts: &Parts) -> Vec<u8> {
    let later = parts.later().map(|start| parts.from(start).unwrap());
    [parts.first()]
        .into_iter()
        .chain(later)
        .flatten()
        .copied()
        .collect()
}

#[test]
fn the_parts_of_a_body_make_the_whole_of_it() {
    let lengths = [
        0,
        1,
        LONGEST_PART,
        LONGEST_PART + 1,
        2 * LONGEST_PART,
        2 * LONGEST_PART + 1,
        LONGEST_BODY,
    ];
    for length in lengths {
        let page = page(HeaderMap::new(), length).unwrap();
        let body = page.body.clone();
        let parts = page.into_parts(&[], &[]);
        assert_eq!(parts.size(), length);
        assert_eq!(put_together(&parts), body);
    }
}

#[test]
fn a_part_starts_only_where_the_one_before_it_ends() {
    let parts = page(HeaderMap::new(), 3 * LONGEST_PART)
        .unwrap()
        .into_parts(&[], &[]);
    let starts: Vec<_> = parts.later().collect();
    assert_eq!(starts, [LONGEST_PART, 2 * LONGEST_PART]);
    for start in [0, 1, LONGEST_PART + 1, 3 * LONGEST_PART, usize::MAX] {
        assert_eq!(parts.from(start), None);
    }
}

#[test]
fn every_answer_fits_one_frame() {
    let mut headers = HeaderMap::new();
    let quotes = HeaderValue::from_bytes(&[b'"'; LONGEST_HEADERS / 128 - 1]).unwrap();
    for _ in 0..128 {
        headers.append("a", quotes.clone());
    }
    for headers in [HeaderMap::new(), headers] {
        let page = page(headers, LONGEST_BODY).unwrap();
        let headers = page.told_headers();
        let left_out: Vec<_> = (0..64).map(|_| "n".repeat(256)).collect();
        let parts = page.into_parts(&headers, &left_out);
        assert!(!parts.first().is_empty());
        let answer = LocalPagesRequestResult {
            status: 200,
            headers,
            size: parts.size() as u64,
            truncated: false,
            body: STANDARD.encode(parts.first()),
            answer_id: Some(uuid::Uuid::new_v4().to_string()),
            left_out,
        };
        let answer = serde_json::to_value(answer).unwrap();
        let frame =
            OutgoingMessage::Response(ResponseFrame::success(&"i".repeat(256), &answer).unwrap());
        assert!(frame.to_wire_text().unwrap().len() <= MAX_PAYLOAD_BYTES as usize);
    }
}

#[test]
fn a_header_keeps_its_bytes_and_a_name_can_come_twice() {
    let mut headers = HeaderMap::new();
    headers.append("set-cookie", HeaderValue::from_static("a=1"));
    headers.append("set-cookie", HeaderValue::from_static("b=2"));
    headers.append("x-name", HeaderValue::from_bytes(b"Zo\xeb").unwrap());
    headers.append("connection", HeaderValue::from_static("keep-alive, x-hop"));
    headers.append("x-hop", HeaderValue::from_static("1"));
    headers.append("transfer-encoding", HeaderValue::from_static("chunked"));
    let told = page(headers, 0).unwrap().told_headers();
    let told: Vec<_> = told
        .iter()
        .map(|header| (header.name.as_str(), header.value.as_str()))
        .collect();
    assert_eq!(
        told,
        [
            ("set-cookie", "a=1"),
            ("set-cookie", "b=2"),
            ("x-name", "Zo\u{eb}")
        ]
    );
}

#[test]
fn what_is_too_large_is_no_answer() {
    let with = |length: usize| {
        let mut headers = HeaderMap::new();
        let value = HeaderValue::from_bytes(&vec![b'a'; length - 1]).unwrap();
        headers.append("a", value);
        page(headers, 0)
    };
    assert!(with(LONGEST_HEADERS).is_some());
    assert!(with(LONGEST_HEADERS + 1).is_none());
    assert!(page(HeaderMap::new(), LONGEST_BODY + 1).is_none());
}
