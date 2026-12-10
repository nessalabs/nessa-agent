use super::*;
use nessa_protocol::nessa_cloud::devices::{headers, request_message, DeviceRecordBody};
use nessa_protocol::nessa_cloud::{decode_hex_64, verify_ed25519};

#[test]
fn spec_ndev_120_signed_out_sends_nothing() {
    let fixture = fixture(&[], phone_now_ms());
    assert_eq!(fixture.cloud.account(), Ok(None));
    assert_eq!(fixture.cloud.gateways(), Err(CloudFailure::SignedOut));
    assert_eq!(
        fixture.cloud.list_phone_record("iPhone"),
        Err(CloudFailure::SignedOut)
    );
    assert!(matches!(
        fixture.cloud.introduction("iPhone"),
        Err(CloudFailure::SignedOut)
    ));
    fixture.cloud.sign_out().unwrap();
    assert_eq!(fixture.directory.count(), 0);
}

#[test]
fn spec_ndev_121_an_expired_account_sends_nothing() {
    let fixture = signed_in();
    let before = fixture.directory.count();
    fixture.wall.set(number(&["phoneToken", "exp"]) * 1000);
    let account = fixture.cloud.account().unwrap().unwrap();
    assert!(fixture.cloud.expired(&account));
    assert_eq!(fixture.cloud.gateways(), Err(CloudFailure::Expired));
    assert_eq!(
        fixture.cloud.list_phone_record("iPhone"),
        Err(CloudFailure::Expired)
    );
    assert!(matches!(
        fixture.cloud.introduction("iPhone"),
        Err(CloudFailure::Expired)
    ));
    assert_eq!(fixture.directory.count(), before);
}

#[test]
fn spec_ndev_122_sign_out_removes_the_record_then_the_keychain_item() {
    let fixture = signed_in();
    fixture.directory.answer(204, Value::Null);
    fixture.cloud.sign_out().unwrap();
    {
        let sent = fixture.directory.sent.lock().unwrap();
        let delete = sent.last().unwrap();
        assert_eq!(delete.method, DirectoryMethod::Delete);
        assert_eq!(delete.url, "https://devices.test/v1/devices/self");
        assert!(delete.body.is_empty());
        let message = request_message(
            "DELETE",
            "/v1/devices/self",
            delete.header(headers::TIMESTAMP).parse().unwrap(),
            delete.header(headers::NONCE),
            b"",
        );
        let signature = decode_hex_64(delete.header(headers::SIGNATURE)).unwrap();
        assert!(verify_ed25519(
            &key(0x33).public_key(),
            &message,
            &signature
        ));
    }
    assert_eq!(fixture.keychain.item(), None);
    assert_eq!(fixture.cloud.account(), Ok(None));
}

#[test]
fn spec_ndev_123_sign_out_removes_the_keychain_item_when_the_directory_fails() {
    for offline in [true, false] {
        let fixture = signed_in();
        if offline {
            fixture.directory.offline.store(true, Ordering::SeqCst);
        } else {
            fixture.directory.refuse(503, "unavailable");
        }
        fixture.cloud.sign_out().unwrap();
        assert_eq!(
            fixture.directory.methods().last(),
            Some(&DirectoryMethod::Delete)
        );
        assert_eq!(fixture.keychain.item(), None);
    }
    let failing = signed_in();
    failing.directory.answer(204, Value::Null);
    failing.keychain.fail_remove.store(true, Ordering::SeqCst);
    assert_eq!(failing.cloud.sign_out(), Err(CloudFailure::Store));
    let unreadable = fixture(&[], phone_now_ms());
    unreadable.keychain.put(b"unreadable");
    unreadable.cloud.sign_out().unwrap();
    assert_eq!(unreadable.keychain.item(), None);
    assert_eq!(unreadable.directory.count(), 0);
}

#[test]
fn spec_ndev_124_a_stale_sequence_is_answered_once_with_one_past_the_current() {
    let fixture = signed_in();
    let current = phone_now_ms() + 500;
    fixture.directory.answer(
        409,
        json!({"ok": false, "code": "stale_seq", "error": "stale", "currentSeq": current}),
    );
    fixture
        .directory
        .answer(200, json!({"ok": true, "seq": current + 1, "expiresAt": 1}));
    assert_eq!(fixture.cloud.list_phone_record("iPhone"), Ok(current + 1));
    {
        let sent = fixture.directory.sent.lock().unwrap();
        let first: DeviceRecordBody = serde_json::from_slice(&sent[1].body).unwrap();
        let second: DeviceRecordBody = serde_json::from_slice(&sent[2].body).unwrap();
        assert_eq!(first.seq, phone_now_ms() + 1);
        assert_eq!(second.seq, current + 1);
        assert_ne!(sent[1].header(headers::NONCE), "");
    }
    fixture
        .directory
        .answer(200, json!({"ok": true, "seq": current + 2, "expiresAt": 1}));
    assert_eq!(fixture.cloud.list_phone_record("iPhone"), Ok(current + 2));

    for _ in 0..2 {
        fixture.directory.answer(
            409,
            json!({"ok": false, "code": "stale_seq", "error": "stale", "currentSeq": current}),
        );
    }
    assert_eq!(
        fixture.cloud.list_phone_record("iPhone"),
        Err(CloudFailure::InvalidAnswer)
    );
}

#[test]
fn spec_ndev_125_every_directory_refusal_is_typed() {
    let fixture = signed_in();
    for (status, code, expected) in [
        (400, "invalid_request", CloudFailure::InvalidAnswer),
        (401, "token_rejected", CloudFailure::SignedOut),
        (401, "signature_rejected", CloudFailure::InvalidAnswer),
        (401, "stale_request", CloudFailure::InvalidAnswer),
        (403, "forbidden", CloudFailure::Refused),
        (403, "max_devices_reached", CloudFailure::Refused),
        (404, "not_found", CloudFailure::InvalidAnswer),
        (409, "stale_seq", CloudFailure::InvalidAnswer),
        (413, "payload_too_large", CloudFailure::InvalidAnswer),
        (429, "rate_limited", CloudFailure::RateLimited),
        (503, "global_cap_reached", CloudFailure::Unavailable),
        (503, "unavailable", CloudFailure::Unavailable),
        (418, "something_new", CloudFailure::InvalidAnswer),
    ] {
        fixture.directory.refuse(status, code);
        assert_eq!(fixture.cloud.gateways(), Err(expected), "{code}");
    }
    fixture.directory.answer(429, Value::Null);
    assert_eq!(fixture.cloud.gateways(), Err(CloudFailure::RateLimited));
    fixture.directory.answer(502, Value::Null);
    assert_eq!(fixture.cloud.gateways(), Err(CloudFailure::Unavailable));
    fixture.directory.answer(200, json!({"ok": true}));
    assert_eq!(fixture.cloud.gateways(), Err(CloudFailure::InvalidAnswer));
    fixture.directory.offline.store(true, Ordering::SeqCst);
    assert_eq!(fixture.cloud.gateways(), Err(CloudFailure::Unreachable));
}

#[test]
fn spec_ndev_126_the_gateway_list_is_a_signed_get() {
    let fixture = signed_in();
    fixture.directory.answer(200, listing(&[]));
    assert_eq!(fixture.cloud.gateways(), Ok(Vec::new()));
    let sent = fixture.directory.sent.lock().unwrap();
    let get = sent.last().unwrap();
    assert_eq!(get.method, DirectoryMethod::Get);
    assert_eq!(get.url, "https://devices.test/v1/devices?kind=gateway");
    assert!(get.body.is_empty());
    let message = request_message(
        "GET",
        "/v1/devices?kind=gateway",
        get.header(headers::TIMESTAMP).parse().unwrap(),
        get.header(headers::NONCE),
        b"",
    );
    let signature = decode_hex_64(get.header(headers::SIGNATURE)).unwrap();
    assert!(verify_ed25519(
        &key(0x33).public_key(),
        &message,
        &signature
    ));
}

#[test]
fn spec_ndev_127_an_introduction_is_signed_by_the_kept_key() {
    let fixture = signed_in();
    let introduction = fixture.cloud.introduction("  ").unwrap();
    assert_eq!(introduction.device_name, "iPhone");
    assert_eq!(introduction.issued_at_ms, phone_now_ms());
    assert_eq!(introduction.account.phone_key(), key(0x33).public_key());
    assert_eq!(
        introduction.account.phone_token(),
        text(&["phoneToken", "token"])
    );
    let signature = introduction.account.sign(b"message");
    assert!(verify_ed25519(
        &key(0x33).public_key(),
        b"message",
        &signature
    ));
}
