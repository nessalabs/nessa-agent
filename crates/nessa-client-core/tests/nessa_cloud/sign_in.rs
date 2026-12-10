use super::*;
use crate::nessa_cloud::{phone_name, DEFAULT_PHONE_NAME};
use nessa_protocol::nessa_cloud::{
    devices::{headers, request_message, valid_nonce, DeviceRecordBody},
    verify_ed25519,
};

#[test]
fn spec_ndev_100_sign_in_keeps_the_key_and_account_and_lists_the_phone_record() {
    let fixture = signed_in();
    let account = fixture.cloud.account().unwrap().unwrap();
    assert_eq!(account.user_id(), "user_2abc");
    assert_eq!(account.tier(), "free");
    assert_eq!(account.email(), Some("saurav@example.test"));
    assert_eq!(account.username(), None);
    assert_eq!(account.expires_at_s(), number(&["phoneToken", "exp"]));
    assert!(!fixture.cloud.expired(&account));

    let sent = fixture.directory.sent.lock().unwrap();
    assert_eq!(sent.len(), 1);
    let put = &sent[0];
    assert_eq!(put.method, DirectoryMethod::Put);
    assert_eq!(put.url, "https://devices.test/v1/devices/self");
    let phone_key = text(&["publicKeys", "phoneKey"]);
    assert_eq!(
        put.header("authorization"),
        format!("Bearer {}", text(&["phoneToken", "token"]))
    );
    assert_eq!(put.header(headers::DEVICE_KIND), "phone");
    assert_eq!(put.header(headers::KEY), phone_key);
    let timestamp = put.header(headers::TIMESTAMP);
    assert_eq!(timestamp, (phone_now_ms() / 1000).to_string());
    let nonce = put.header(headers::NONCE);
    assert!(valid_nonce(nonce));
    let message = request_message(
        "PUT",
        "/v1/devices/self",
        timestamp.parse().unwrap(),
        nonce,
        &put.body,
    );
    let signature: [u8; 64] =
        nessa_protocol::nessa_cloud::decode_hex_64(put.header(headers::SIGNATURE)).unwrap();
    assert!(verify_ed25519(
        &key(0x33).public_key(),
        &message,
        &signature
    ));

    let body: DeviceRecordBody = serde_json::from_slice(&put.body).unwrap();
    assert_eq!(body.kind, DeviceKind::Phone);
    assert_eq!(body.seq, number(&["phoneRecord", "seq"]));
    assert_eq!(body.issued_at_ms, number(&["phoneRecord", "issuedAtMs"]));
    assert_eq!(body.name, text(&["phoneRecord", "name"]));
    assert_eq!(body.platform, "ios");
    assert_eq!(body.relay, None);
    assert_eq!(body.native_key, None);
    assert_eq!(body.native_signature, None);
    assert_eq!(
        body.account_signature,
        text(&["phoneRecord", "accountSignature"])
    );
}

#[test]
fn spec_ndev_101_the_browser_opens_the_phone_page_for_this_phones_key() {
    let fixture = fixture(&[0x33, 0x44], phone_now_ms());
    let browser = Browser::new(|_: &str| None);
    assert_eq!(
        fixture.cloud.sign_in(&browser, "", Some("github")),
        Err(CloudFailure::NotFinished)
    );
    let shown = browser.shown.lock().unwrap();
    let url = url::Url::parse(&shown[0]).unwrap();
    assert_eq!(url.origin().ascii_serialization(), "https://cloud.test");
    assert_eq!(url.path(), "/phone/enroll");
    assert_eq!(
        query(&shown[0], "phone_key").unwrap(),
        text(&["publicKeys", "phoneKey"])
    );
    assert_eq!(
        query(&shown[0], "state").unwrap(),
        URL_SAFE_NO_PAD.encode([0x44; 24])
    );
    assert_eq!(query(&shown[0], "redirect_uri").unwrap(), CALLBACK);
    assert_eq!(query(&shown[0], "provider").unwrap(), "github");
    assert_eq!(fixture.keychain.item(), None);
    assert_eq!(fixture.directory.count(), 0);
}

#[test]
fn spec_ndev_102_an_answer_for_another_sign_in_is_refused() {
    let fixture = fixture(&[0x33, 0x44], phone_now_ms());
    let bundle = vector_bundle();
    let browser =
        Browser::new(move |_: &str| Some(format!("{CALLBACK}?state=another&bundle={bundle}")));
    assert_eq!(
        fixture.cloud.sign_in(&browser, "", None),
        Err(CloudFailure::InvalidAnswer)
    );
    assert_eq!(fixture.keychain.item(), None);
    assert_eq!(fixture.directory.count(), 0);
}

#[test]
fn spec_ndev_103_a_token_for_another_phone_key_is_refused() {
    let fixture = fixture(&[0x55, 0x44], phone_now_ms());
    assert_eq!(
        fixture
            .cloud
            .sign_in(&Browser::new(answering_with(vector_bundle())), "", None),
        Err(CloudFailure::InvalidAnswer)
    );
    assert_eq!(fixture.keychain.item(), None);
    assert_eq!(fixture.directory.count(), 0);
}

#[test]
fn spec_ndev_104_an_expired_token_is_refused_as_expired() {
    let fixture = fixture(&[0x33, 0x44], number(&["phoneToken", "exp"]) * 1000);
    assert_eq!(
        fixture
            .cloud
            .sign_in(&Browser::new(answering_with(vector_bundle())), "", None),
        Err(CloudFailure::Expired)
    );
    assert_eq!(fixture.keychain.item(), None);
}

#[test]
fn spec_ndev_105_a_declined_sign_in_is_refused() {
    let fixture = fixture(&[0x33, 0x44], phone_now_ms());
    let browser = Browser::new(|url: &str| {
        let state = query(url, "state").unwrap();
        Some(format!("{CALLBACK}?state={state}&error=access_denied"))
    });
    assert_eq!(
        fixture.cloud.sign_in(&browser, "", None),
        Err(CloudFailure::Refused)
    );
    let other = Browser::new(|url: &str| {
        let state = query(url, "state").unwrap();
        Some(format!("{CALLBACK}?state={state}&error=server_error"))
    });
    assert_eq!(
        fixture.cloud.sign_in(&other, "", None),
        Err(CloudFailure::InvalidAnswer)
    );
    assert_eq!(fixture.keychain.item(), None);
}

#[test]
fn spec_ndev_106_a_forged_or_disagreeing_bundle_is_refused() {
    let phone = key(0x33);
    let iat = number(&["phoneToken", "iat"]);
    let exp = number(&["phoneToken", "exp"]);
    let forged = phone_token(0x09, "user_2abc", &phone, iat, exp);
    let genuine = text(&["phoneToken", "token"]);
    for bundle in [
        bundle("user_2abc", "free", exp, &forged),
        bundle("user_other", "free", exp, &genuine),
        bundle("user_2abc", "pro", exp, &genuine),
        bundle("user_2abc", "free", exp + 1, &genuine),
        URL_SAFE_NO_PAD.encode(b"{\"userId\":\"user_2abc\"}"),
        "not base64!".to_owned(),
    ] {
        let fixture = fixture(&[0x33, 0x44], phone_now_ms());
        assert_eq!(
            fixture
                .cloud
                .sign_in(&Browser::new(answering_with(bundle)), "", None),
            Err(CloudFailure::InvalidAnswer)
        );
        assert_eq!(fixture.keychain.item(), None);
        assert_eq!(fixture.directory.count(), 0);
    }
}

#[test]
fn spec_ndev_107_a_sign_out_while_the_sheet_is_open_supersedes_the_sign_in() {
    let fixture = fixture(&[0x33, 0x44], phone_now_ms());
    let cloud = fixture.cloud.clone();
    let answer = answering_with(vector_bundle());
    let browser = Browser::new(move |url: &str| {
        cloud.sign_out().unwrap();
        answer(url)
    });
    assert_eq!(
        fixture.cloud.sign_in(&browser, "", None),
        Err(CloudFailure::Superseded)
    );
    assert_eq!(fixture.keychain.item(), None);
    assert_eq!(fixture.directory.count(), 0);
}

#[test]
fn spec_ndev_108_the_account_is_kept_when_listing_the_phone_record_fails() {
    let fixture = fixture(&[0x33, 0x44], phone_now_ms());
    fixture.directory.offline.store(true, Ordering::SeqCst);
    let account = fixture
        .cloud
        .sign_in(&Browser::new(answering_with(vector_bundle())), "", None)
        .unwrap();
    assert_eq!(account.user_id(), "user_2abc");
    assert_eq!(fixture.cloud.account().unwrap(), Some(account));
    assert_eq!(fixture.directory.methods(), vec![DirectoryMethod::Put]);
}

#[test]
fn spec_ndev_109_a_kept_key_is_reused_by_the_next_sign_in() {
    let fixture = signed_in();
    let kept = fixture.keychain.item().unwrap();
    fixture
        .directory
        .answer(200, json!({"ok": true, "seq": 1, "expiresAt": 1}));
    fixture
        .cloud
        .sign_in(&Browser::new(answering_with(vector_bundle())), "", None)
        .unwrap();
    let sent = fixture.directory.sent.lock().unwrap();
    assert_eq!(
        sent[1].header(headers::KEY),
        text(&["publicKeys", "phoneKey"])
    );
    let second: DeviceRecordBody = serde_json::from_slice(&sent[1].body).unwrap();
    assert_eq!(second.seq, phone_now_ms() + 1);
    assert_ne!(fixture.keychain.item().unwrap(), kept);
}

#[test]
fn spec_ndev_110_keychain_failures_are_store_failures() {
    let fixture = fixture(&[0x33, 0x44], phone_now_ms());
    fixture.keychain.fail_save.store(true, Ordering::SeqCst);
    assert_eq!(
        fixture
            .cloud
            .sign_in(&Browser::new(answering_with(vector_bundle())), "", None),
        Err(CloudFailure::Store)
    );
    assert_eq!(fixture.directory.count(), 0);
    fixture.keychain.fail_load.store(true, Ordering::SeqCst);
    assert_eq!(fixture.cloud.account(), Err(CloudFailure::Store));
    assert_eq!(fixture.cloud.gateways(), Err(CloudFailure::Store));
    fixture.keychain.fail_load.store(false, Ordering::SeqCst);
    fixture.keychain.put(b"not the kept item");
    assert_eq!(fixture.cloud.account(), Err(CloudFailure::Store));
}

#[test]
fn spec_ndev_111_a_phone_name_passes_the_record_rules() {
    assert_eq!(phone_name("  Saurav’s iPhone  "), "Saurav’s iPhone");
    assert_eq!(phone_name(""), DEFAULT_PHONE_NAME);
    assert_eq!(phone_name("   "), DEFAULT_PHONE_NAME);
    assert_eq!(phone_name("bad\u{0007}name"), DEFAULT_PHONE_NAME);
    assert_eq!(phone_name("right\u{202E}to left"), DEFAULT_PHONE_NAME);
    let long = "é".repeat(40);
    let cut = phone_name(&long);
    assert_eq!(cut, "é".repeat(32));
    assert_eq!(phone_name(&format!("{}x", "a".repeat(64))), "a".repeat(64));
}
