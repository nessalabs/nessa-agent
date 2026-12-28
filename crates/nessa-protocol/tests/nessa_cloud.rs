use nessa_protocol::nessa_cloud::{
    decode_hex_32,
    defaults::{DefaultsProblem, NessaCloudDefaults},
    device_name::{validate_name, NameProblem},
    fingerprint::{short_fingerprint, short_fingerprint_of, spki_fingerprint},
};
use serde_json::Value;

const VECTORS: &str = include_str!("../../../protocol/fixtures/device-fingerprint-vectors.json");

#[test]
fn spec_ndev_008_fingerprint_of_device_key() {
    let vectors: Value = serde_json::from_str(VECTORS).unwrap();
    let text = |name: &str| vectors[name].as_str().unwrap();
    let key = decode_hex_32(text("deviceKey")).unwrap();
    let full = spki_fingerprint(&key);
    assert_eq!(full, text("fingerprint"));
    assert_eq!(short_fingerprint(&full).unwrap(), text("shortFingerprint"));
    assert_eq!(short_fingerprint_of(&key), text("shortFingerprint"));
    assert_eq!(short_fingerprint("abc"), None);
    assert_eq!(short_fingerprint("zzzzzzzzzzzzzzzzzz"), None);
}

#[test]
fn spec_ndev_009_a_device_name_is_short_and_says_what_it_shows() {
    for name in [
        "",
        "  ",
        "\u{200B}\u{FEFF} ",
        &"a".repeat(65),
        "a\nb",
        "a\u{202E}b",
        "a\u{2028}b",
        "a\u{2069}",
    ] {
        assert_eq!(validate_name(name), Err(NameProblem), "{name:?}");
    }
    for name in [
        "a",
        &"a".repeat(64),
        "Ada\u{2019}s iPhone \u{1F4F1}",
        "\u{1F468}\u{200D}\u{1F467} iPhone",
    ] {
        assert_eq!(validate_name(name), Ok(()), "{name:?}");
    }
}

#[test]
fn spec_ndev_011_the_defaults_name_each_address_once() {
    let released = NessaCloudDefaults::released();
    for address in [
        &released.web_url,
        &released.pages_url,
        &released.service_url,
    ] {
        assert_eq!((address.scheme(), address.path()), ("https", "/"));
    }
    let key = "8a88e3dd7409f195fd52db2d3cba5d72ca6709bf1d94121bf3748801b40f6f5c";
    let described = |service: &str, issuer: &str, extra: &str| {
        let text = format!(
            r#"{{"webUrl":"http://localhost:3000","pagesUrl":"https://g.h","serviceUrl":"{service}","issuerPublicKey":"{issuer}"{extra}}}"#
        );
        NessaCloudDefaults::parse(text.as_bytes())
    };
    assert!(described("http://127.0.0.1:8787", key, "").is_ok());
    for (service, issuer, extra, problem) in [
        ("http://i.j", key, "", DefaultsProblem::Url),
        ("https://i.j", "00", "", DefaultsProblem::IssuerKey),
        (
            "https://i.j",
            key,
            r#","hooksUrl":"https://c.d""#,
            DefaultsProblem::Malformed,
        ),
    ] {
        assert_eq!(described(service, issuer, extra), Err(problem));
    }
}

#[test]
fn spec_cloudcall_010_the_service_is_apart_from_where_pages_open() {
    let released = NessaCloudDefaults::released();
    let service = released.service_url.host_str().unwrap();
    let pages = released.pages_url.host_str().unwrap();
    assert_ne!(service, pages);
    assert!(!service.ends_with(&format!(".{pages}")));
}
