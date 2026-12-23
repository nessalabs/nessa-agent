use crate::pairing::wire::{
    decode_reply, decode_request, encode_introduction_refused, encode_request, AccountIntroduction,
    NativePairingReply, NativePairingRequest, NativeWireError, PhoneOnListIntroduction,
    MAX_ENROLLMENT_ENVELOPE_BYTES,
};
use nessa_auth::domain::pairing::{AttemptId, IntroductionRefusal};
use serde_json::{json, Value};

fn introduction() -> AccountIntroduction {
    AccountIntroduction {
        attempt: AttemptId::new([0x55; 16]),
        phone_token: "eyJ1c2VyX2lkIjoidXNlcl8yYWJjIn0.c2ln".into(),
        phone_key: [0x17; 32],
        device_name: "Saurav\u{2019}s iPhone".into(),
        platform: "ios".into(),
        issued_at_ms: 1_765_400_000_123,
        signature: [0x5b; 64],
    }
}

#[test]
fn spec_ndev_012_introduce_round_trips_every_field() {
    let encoded = encode_request(&NativePairingRequest::Introduce(introduction())).unwrap();
    let value: Value = serde_json::from_slice(&encoded).unwrap();
    assert_eq!(value["kind"], "introduce");
    assert_eq!(value["phoneToken"], "eyJ1c2VyX2lkIjoidXNlcl8yYWJjIn0.c2ln");
    assert_eq!(value["issuedAtMs"], 1_765_400_000_123_u64);
    assert_eq!(value["signature"].as_array().unwrap().len(), 64);
    match decode_request(&encoded).unwrap() {
        NativePairingRequest::Introduce(decoded) => assert_eq!(decoded, introduction()),
        other => panic!("decoded {other:?}"),
    }
}

#[test]
fn spec_ndev_013_introduce_refuses_wrong_lengths_and_unknown_fields() {
    let encoded = encode_request(&NativePairingRequest::Introduce(introduction())).unwrap();
    let base: Value = serde_json::from_slice(&encoded).unwrap();
    let mut short_signature = base.clone();
    short_signature["signature"] = json!(vec![1; 63]);
    let mut short_key = base.clone();
    short_key["phoneKey"] = json!(vec![1; 31]);
    let mut short_attempt = base.clone();
    short_attempt["attempt"] = json!(vec![1; 15]);
    let mut extra = base.clone();
    extra["grant"] = json!("conversation.write");
    let mut missing = base;
    missing.as_object_mut().unwrap().remove("platform");
    for value in [short_signature, short_key, short_attempt, extra, missing] {
        assert_eq!(
            decode_request(&serde_json::to_vec(&value).unwrap()).unwrap_err(),
            NativeWireError::Invalid
        );
    }
    let oversized = AccountIntroduction {
        phone_token: "a".repeat(MAX_ENROLLMENT_ENVELOPE_BYTES),
        ..introduction()
    };
    assert_eq!(
        encode_request(&NativePairingRequest::Introduce(oversized)).unwrap_err(),
        NativeWireError::TooLarge
    );
}

#[test]
fn spec_ndev_014_every_refusal_cause_round_trips_and_says_nothing_else() {
    for (cause, wire) in [
        (IntroductionRefusal::NotThisAccount, "notThisAccount"),
        (IntroductionRefusal::Unavailable, "unavailable"),
        (IntroductionRefusal::Busy, "busy"),
        (IntroductionRefusal::RecentlyDeclined, "recentlyDeclined"),
        (IntroductionRefusal::Invalid, "invalid"),
    ] {
        let encoded = encode_introduction_refused(cause).unwrap();
        assert_eq!(
            serde_json::from_slice::<Value>(&encoded).unwrap(),
            json!({"kind": "introductionRefused", "cause": wire})
        );
        match decode_reply(&encoded).unwrap() {
            NativePairingReply::IntroductionRefused(decoded) => assert_eq!(decoded, cause),
            other => panic!("decoded {other:?}"),
        }
    }
    assert!(decode_reply(br#"{"kind":"introductionRefused","cause":"signedOut"}"#).is_err());
}

fn device_introduction() -> PhoneOnListIntroduction {
    PhoneOnListIntroduction {
        attempt: AttemptId::new([0x55; 16]),
        account: "account_a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1".into(),
        device: "device_d1d1d1d1d1d1d1d1d1d1d1d1d1d1d1d1".into(),
        sign_in: "sign_in_1".into(),
        device_name: "Saurav\u{2019}s iPhone".into(),
        platform: "ios".into(),
        issued_at_ms: 1_765_400_000_123,
        signature: [0x5b; 64],
    }
}

#[test]
fn spec_ndev_064_a_phone_introduces_itself_without_its_token() {
    let request = NativePairingRequest::IntroduceDevice(device_introduction());
    let encoded = encode_request(&request).unwrap();
    let value: Value = serde_json::from_slice(&encoded).unwrap();
    assert_eq!(
        value,
        json!({
            "kind": "introduceDevice",
            "attempt": vec![0x55; 16],
            "account": "account_a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1",
            "device": "device_d1d1d1d1d1d1d1d1d1d1d1d1d1d1d1d1",
            "signIn": "sign_in_1",
            "deviceName": "Saurav\u{2019}s iPhone",
            "platform": "ios",
            "issuedAtMs": 1_765_400_000_123_u64,
            "signature": vec![0x5b; 64],
        })
    );
    match decode_request(&encoded).unwrap() {
        NativePairingRequest::IntroduceDevice(decoded) => {
            assert_eq!(decoded, device_introduction());
        }
        other => panic!("decoded {other:?}"),
    }
    let mut extra = value.clone();
    extra["token"] = json!("t");
    let mut short = value.clone();
    short["signature"] = json!(vec![1; 63]);
    let mut missing = value;
    missing.as_object_mut().unwrap().remove("signIn");
    for value in [extra, short, missing] {
        assert_eq!(
            decode_request(&serde_json::to_vec(&value).unwrap()).unwrap_err(),
            NativeWireError::Invalid
        );
    }
}
