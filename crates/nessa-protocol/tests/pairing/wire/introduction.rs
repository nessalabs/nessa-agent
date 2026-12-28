use crate::pairing::wire::{
    decode_reply, decode_request, encode_introduction_refused, encode_request, NativePairingReply,
    NativePairingRequest, NativeWireError, PhoneOnListIntroduction, MAX_ENROLLMENT_ENVELOPE_BYTES,
};
use nessa_auth_pairing::{domain::pairing::AttemptId, domain::pairing::IntroductionRefusal};
use serde_json::{json, Value};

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

#[test]
fn spec_ndev_064_an_introduction_longer_than_an_envelope_is_not_sent() {
    let oversized = PhoneOnListIntroduction {
        account: "a".repeat(MAX_ENROLLMENT_ENVELOPE_BYTES),
        ..device_introduction()
    };
    assert_eq!(
        encode_request(&NativePairingRequest::IntroduceDevice(oversized)).unwrap_err(),
        NativeWireError::TooLarge
    );
}

#[test]
fn spec_ndev_064_an_introduction_by_token_is_not_a_request() {
    let token = json!({
        "kind": "introduce",
        "attempt": vec![0x55; 16],
        "phoneToken": "eyJ1c2VyX2lkIjoidXNlcl8yYWJjIn0.c2ln",
        "phoneKey": vec![0x17; 32],
        "deviceName": "iPhone",
        "platform": "ios",
        "issuedAtMs": 1,
        "signature": vec![0x5b; 64],
    });
    assert_eq!(
        decode_request(&serde_json::to_vec(&token).unwrap()).unwrap_err(),
        NativeWireError::Invalid
    );
}
