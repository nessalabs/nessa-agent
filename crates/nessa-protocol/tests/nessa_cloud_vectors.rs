use nessa_auth::adapters::pairing::NativeIdentity;
use nessa_auth::application::pairing::PrivateKeyMaterial;
use nessa_protocol::nessa_cloud::{
    decode_hex_32, decode_hex_64,
    defaults::{parse_service_base, DefaultsProblem, NessaCloudDefaults},
    devices::{
        request_message, validate_name, validate_platform, validate_relay,
        DeviceIntroductionMessage, DeviceKind, DeviceRecord, DeviceRecordBody, IntroductionMessage,
        ListedDevice, RecordProblem,
    },
    encode_hex,
    fingerprint::{short_fingerprint, short_fingerprint_of, spki_fingerprint},
    tokens::{
        open_signed_token, sign_token, verify_admission_token, verify_phone_token, verify_token,
        PhoneCallbackBundleWire, SignedPurgeClaimsWire, TokenProblem, ADMISSION_CONTEXT,
        PHONE_CONTEXT, PURGE_CONTEXT,
    },
    verify_ed25519,
};
use ring::signature::{Ed25519KeyPair, KeyPair};
use serde_json::Value;
use zeroize::Zeroizing;

const VECTORS: &str = include_str!("../../../protocol/fixtures/nessa-cloud-devices-vectors.json");

fn vectors() -> Value {
    serde_json::from_str(VECTORS).unwrap()
}

fn text<'a>(value: &'a Value, path: &[&str]) -> &'a str {
    path.iter()
        .fold(value, |node, key| &node[*key])
        .as_str()
        .unwrap()
}

fn number(value: &Value, path: &[&str]) -> u64 {
    path.iter()
        .fold(value, |node, key| &node[*key])
        .as_u64()
        .unwrap()
}

fn pair(seed_hex: &str) -> Ed25519KeyPair {
    Ed25519KeyPair::from_seed_unchecked(&decode_hex_32(seed_hex).unwrap()).unwrap()
}

fn public(seed_hex: &str) -> [u8; 32] {
    pair(seed_hex).public_key().as_ref().try_into().unwrap()
}

fn sign(seed_hex: &str, message: &[u8]) -> [u8; 64] {
    pair(seed_hex).sign(message).as_ref().try_into().unwrap()
}

fn unhex(text: &str) -> Vec<u8> {
    (0..text.len())
        .step_by(2)
        .map(|index| u8::from_str_radix(&text[index..index + 2], 16).unwrap())
        .collect()
}

fn gateway_record(v: &Value) -> DeviceRecord {
    DeviceRecord {
        kind: DeviceKind::Gateway,
        user_id: text(v, &["gatewayRecord", "userId"]).to_owned(),
        account_key: public(text(v, &["seeds", "macAccountKey"])),
        native_key: Some(public(text(v, &["seeds", "macNativeKey"]))),
        seq: number(v, &["gatewayRecord", "seq"]),
        issued_at_ms: number(v, &["gatewayRecord", "issuedAtMs"]),
        name: text(v, &["gatewayRecord", "name"]).to_owned(),
        platform: text(v, &["gatewayRecord", "platform"]).to_owned(),
        relay: Some(text(v, &["gatewayRecord", "relay"]).to_owned()),
    }
}

fn phone_record(v: &Value) -> DeviceRecord {
    DeviceRecord {
        kind: DeviceKind::Phone,
        user_id: text(v, &["phoneRecord", "userId"]).to_owned(),
        account_key: public(text(v, &["seeds", "phoneKey"])),
        native_key: None,
        seq: number(v, &["phoneRecord", "seq"]),
        issued_at_ms: number(v, &["phoneRecord", "issuedAtMs"]),
        name: text(v, &["phoneRecord", "name"]).to_owned(),
        platform: text(v, &["phoneRecord", "platform"]).to_owned(),
        relay: None,
    }
}

#[test]
fn spec_ndev_001_public_keys_match_seeds() {
    let v = vectors();
    for (seed, key) in [
        ("issuer", "issuerPublic"),
        ("macAccountKey", "macAccountKey"),
        ("macNativeKey", "macNativeKey"),
        ("phoneKey", "phoneKey"),
        ("phoneDeviceKey", "phoneDeviceKey"),
    ] {
        assert_eq!(
            encode_hex(&public(text(&v, &["seeds", seed]))),
            text(&v, &["publicKeys", key])
        );
    }
}

#[test]
fn spec_ndev_002_gateway_record_bytes_and_signatures() {
    let v = vectors();
    let record = gateway_record(&v);
    record.validate().unwrap();
    let message = record.message().unwrap();
    assert_eq!(
        encode_hex(&message),
        text(&v, &["gatewayRecord", "messageHex"])
    );
    assert_eq!(
        encode_hex(&record.digest().unwrap()),
        text(&v, &["gatewayRecord", "sha256"])
    );
    let account_signature = sign(text(&v, &["seeds", "macAccountKey"]), &message);
    assert_eq!(
        encode_hex(&account_signature),
        text(&v, &["gatewayRecord", "accountSignature"])
    );
    let native = NativeIdentity::restore(PrivateKeyMaterial::new(Zeroizing::new(
        decode_hex_32(text(&v, &["seeds", "macNativeKey"])).unwrap(),
    )))
    .unwrap();
    let native_signature = native
        .sign_device_record(&record.digest().unwrap())
        .unwrap();
    assert_eq!(
        encode_hex(&native_signature),
        text(&v, &["gatewayRecord", "nativeSignature"])
    );
    assert_eq!(
        sign(
            text(&v, &["seeds", "macNativeKey"]),
            &record.native_message().unwrap()
        ),
        native_signature
    );
    assert!(record.verify_account_signature(&account_signature));
    assert!(record.verify_native_signature(&native_signature));
    let mut moved = record.clone();
    moved.relay = Some("relay.example.com:443".into());
    assert!(!moved.verify_account_signature(&account_signature));
    assert!(!moved.verify_native_signature(&native_signature));
}

#[test]
fn spec_ndev_003_phone_record_bytes_and_signature() {
    let v = vectors();
    let record = phone_record(&v);
    record.validate().unwrap();
    let message = record.message().unwrap();
    assert_eq!(
        encode_hex(&message),
        text(&v, &["phoneRecord", "messageHex"])
    );
    let signature = sign(text(&v, &["seeds", "phoneKey"]), &message);
    assert_eq!(
        encode_hex(&signature),
        text(&v, &["phoneRecord", "accountSignature"])
    );
    assert!(!record.verify_native_signature(&signature));
}

#[test]
fn spec_ndev_004_tokens_reproduce_and_verify() {
    let v = vectors();
    let issuer_seed = text(&v, &["seeds", "issuer"]);
    let issuer = public(issuer_seed);
    for (name, context) in [
        ("phoneToken", PHONE_CONTEXT),
        ("hooksAdmissionToken", ADMISSION_CONTEXT),
        ("purgeToken", PURGE_CONTEXT),
    ] {
        let token = text(&v, &[name, "token"]);
        let payload = open_signed_token(token, context, &issuer).unwrap();
        assert_eq!(
            sign_token(&payload, context, |message| sign(issuer_seed, message)),
            token
        );
        for other in [PHONE_CONTEXT, ADMISSION_CONTEXT, PURGE_CONTEXT] {
            if other != context {
                assert_eq!(
                    open_signed_token(token, other, &issuer),
                    Err(TokenProblem::Signature)
                );
            }
        }
    }
    let phone = verify_phone_token(text(&v, &["phoneToken", "token"]), &issuer).unwrap();
    assert_eq!(phone.user_id, "user_2abc");
    assert_eq!(phone.phone_key, text(&v, &["publicKeys", "phoneKey"]));
    assert_eq!(phone.tier, text(&v, &["phoneToken", "tier"]));
    assert_eq!(phone.iat, number(&v, &["phoneToken", "iat"]));
    assert_eq!(phone.exp, number(&v, &["phoneToken", "exp"]));
    let admission =
        verify_admission_token(text(&v, &["hooksAdmissionToken", "token"]), &issuer).unwrap();
    assert_eq!(
        admission.gateway_key,
        text(&v, &["publicKeys", "macAccountKey"])
    );
    let purge: SignedPurgeClaimsWire =
        verify_token(text(&v, &["purgeToken", "token"]), PURGE_CONTEXT, &issuer).unwrap();
    assert_eq!(purge.exp, number(&v, &["purgeToken", "exp"]));
}

#[test]
fn spec_ndev_005_forged_tokens_are_refused() {
    let v = vectors();
    let issuer = public(text(&v, &["seeds", "issuer"]));
    let token = text(&v, &["phoneToken", "token"]);
    let other_issuer = public(&"02".repeat(32));
    assert_eq!(
        verify_phone_token(token, &other_issuer),
        Err(TokenProblem::Signature)
    );
    let (payload, signature) = token.split_once('.').unwrap();
    let forged_payload = sign_token(
        br#"{"user_id":"user_other","phone_key":"00","tier":"free","iat":1,"exp":2}"#,
        PHONE_CONTEXT,
        |message| sign(&"02".repeat(32), message),
    );
    assert_eq!(
        verify_phone_token(&forged_payload, &issuer),
        Err(TokenProblem::Signature)
    );
    assert!(verify_phone_token(&format!("{payload}x.{signature}"), &issuer).is_err());
    assert_eq!(
        verify_phone_token("no-dot", &issuer),
        Err(TokenProblem::Encoding)
    );
    let extra_field = sign_token(
        br#"{"user_id":"u","phone_key":"k","tier":"free","iat":1,"exp":2,"admin":true}"#,
        PHONE_CONTEXT,
        |message| sign(text(&v, &["seeds", "issuer"]), message),
    );
    assert_eq!(
        verify_phone_token(&extra_field, &issuer),
        Err(TokenProblem::MalformedJson)
    );
    assert_eq!(
        verify_phone_token(&"a".repeat(5000), &issuer),
        Err(TokenProblem::Encoding)
    );
}

#[test]
fn spec_ndev_006_request_message_and_signature() {
    let v = vectors();
    let message = request_message(
        text(&v, &["request", "method"]),
        text(&v, &["request", "path"]),
        number(&v, &["request", "timestamp"]),
        text(&v, &["request", "nonce"]),
        text(&v, &["request", "body"]).as_bytes(),
    );
    assert_eq!(encode_hex(&message), text(&v, &["request", "messageHex"]));
    let signature = sign(text(&v, &["seeds", "phoneKey"]), &message);
    assert_eq!(
        encode_hex(&signature),
        text(&v, &["request", "signatureByPhoneKey"])
    );
    assert!(verify_ed25519(
        &public(text(&v, &["seeds", "phoneKey"])),
        &message,
        &signature
    ));
}

#[test]
fn spec_ndev_007_introduce_message_and_signature() {
    let v = vectors();
    let introduction = IntroductionMessage {
        native_key: public(text(&v, &["seeds", "macNativeKey"])),
        device_key: public(text(&v, &["seeds", "phoneDeviceKey"])),
        attempt: unhex(text(&v, &["introduce", "attemptHex"]))
            .try_into()
            .unwrap(),
        issued_at_ms: number(&v, &["introduce", "issuedAtMs"]),
        phone_token: text(&v, &["phoneToken", "token"]),
        device_name: text(&v, &["introduce", "deviceName"]),
        platform: text(&v, &["introduce", "platform"]),
    };
    let message = introduction.bytes().unwrap();
    assert_eq!(encode_hex(&message), text(&v, &["introduce", "messageHex"]));
    let signature = sign(text(&v, &["seeds", "phoneKey"]), &message);
    assert_eq!(
        encode_hex(&signature),
        text(&v, &["introduce", "signature"])
    );
    let phone_key = public(text(&v, &["seeds", "phoneKey"]));
    assert!(introduction.verify(&phone_key, &signature));
    let other_device = IntroductionMessage {
        device_key: [9; 32],
        ..introduction.clone()
    };
    assert!(!other_device.verify(&phone_key, &signature));
    let other_mac = IntroductionMessage {
        native_key: [9; 32],
        ..introduction
    };
    assert!(!other_mac.verify(&phone_key, &signature));
}

#[test]
fn spec_ndev_008_fingerprint_of_device_key() {
    let v = vectors();
    let key = public(text(&v, &["seeds", "phoneDeviceKey"]));
    let full = spki_fingerprint(&key);
    assert_eq!(full, text(&v, &["fingerprint", "phoneDeviceFingerprint"]));
    assert_eq!(
        short_fingerprint(&full).unwrap(),
        text(&v, &["fingerprint", "phoneDeviceShortFingerprint"])
    );
    assert_eq!(
        short_fingerprint_of(&key),
        text(&v, &["fingerprint", "phoneDeviceShortFingerprint"])
    );
    assert_eq!(short_fingerprint("abc"), None);
    assert_eq!(short_fingerprint("zzzzzzzzzzzzzzzzzz"), None);
}

#[test]
fn spec_ndev_009_record_validation_follows_the_directory_rules() {
    assert_eq!(validate_name(""), Err(RecordProblem::Name));
    assert_eq!(validate_name(&"a".repeat(65)), Err(RecordProblem::Name));
    assert!(validate_name(&"a".repeat(64)).is_ok());
    for refused in [
        '\u{0007}', '\u{0085}', '\u{2028}', '\u{2029}', '\u{202A}', '\u{202E}', '\u{2066}',
        '\u{2069}',
    ] {
        assert_eq!(
            validate_name(&format!("Mac{refused}")),
            Err(RecordProblem::Name)
        );
    }
    assert!(validate_name("Saurav\u{2019}s iPhone").is_ok());
    assert!(validate_platform(DeviceKind::Phone, "ios").is_ok());
    assert!(validate_platform(DeviceKind::Phone, "macos").is_err());
    for platform in ["macos", "linux", "windows"] {
        assert!(validate_platform(DeviceKind::Gateway, platform).is_ok());
    }
    assert!(validate_platform(DeviceKind::Gateway, "ios").is_err());
    for relay in [
        "relay.nessalabs.ai:443",
        "a:1",
        "a-b.c:65535",
        "localhost:8080",
    ] {
        assert!(validate_relay(relay).is_ok(), "{relay}");
    }
    for relay in [
        "relay.nessalabs.ai",
        "relay.nessalabs.ai:0",
        "relay.nessalabs.ai:65536",
        "relay.nessalabs.ai:0443",
        "Relay.nessalabs.ai:443",
        "-relay.ai:443",
        "relay-.ai:443",
        "relay..ai:443",
        ":443",
        "[::1]:443",
    ] {
        assert_eq!(validate_relay(relay), Err(RecordProblem::Relay), "{relay}");
    }
    let long = format!("{}.ai:443", "a".repeat(250));
    assert_eq!(validate_relay(&long), Err(RecordProblem::Relay));
    let v = vectors();
    let mut record = gateway_record(&v);
    record.relay = None;
    assert_eq!(record.validate(), Err(RecordProblem::Relay));
    let mut record = gateway_record(&v);
    record.native_key = None;
    assert_eq!(record.validate(), Err(RecordProblem::NativeKey));
    let mut record = phone_record(&v);
    record.relay = Some("relay.nessalabs.ai:443".into());
    assert_eq!(record.validate(), Err(RecordProblem::Relay));
    let mut record = phone_record(&v);
    record.seq = 0;
    assert_eq!(record.validate(), Err(RecordProblem::Seq));
    record.seq = 1 << 53;
    assert_eq!(record.validate(), Err(RecordProblem::Seq));
}

#[test]
fn spec_ndev_010_wire_bodies_match_the_directory_shapes() {
    let v = vectors();
    let record = gateway_record(&v);
    let account = decode_hex_64(text(&v, &["gatewayRecord", "accountSignature"])).unwrap();
    let native = decode_hex_64(text(&v, &["gatewayRecord", "nativeSignature"])).unwrap();
    let body = DeviceRecordBody::from_signed(&record, &account, Some(&native));
    let json = serde_json::to_value(&body).unwrap();
    assert_eq!(json["kind"], "gateway");
    assert_eq!(json["issuedAtMs"], 1_765_400_000_000_u64);
    assert_eq!(json["relay"], "relay.nessalabs.ai:443");
    assert_eq!(json["nativeKey"], text(&v, &["publicKeys", "macNativeKey"]));
    let phone = DeviceRecordBody::from_signed(&phone_record(&v), &account, None);
    let json = serde_json::to_value(&phone).unwrap();
    assert_eq!(json["relay"], Value::Null);
    assert_eq!(json["nativeKey"], Value::Null);
    assert_eq!(json["nativeSignature"], Value::Null);

    let listed: ListedDevice = serde_json::from_value(serde_json::json!({
        "kind": "gateway",
        "accountKey": text(&v, &["publicKeys", "macAccountKey"]),
        "nativeKey": text(&v, &["publicKeys", "macNativeKey"]),
        "seq": 1_765_400_000_000_u64,
        "issuedAtMs": 1_765_400_000_000_u64,
        "name": text(&v, &["gatewayRecord", "name"]),
        "platform": "macos",
        "relay": "relay.nessalabs.ai:443",
        "accountSignature": text(&v, &["gatewayRecord", "accountSignature"]),
        "nativeSignature": text(&v, &["gatewayRecord", "nativeSignature"]),
        "attestation": text(&v, &["hooksAdmissionToken", "token"]),
        "updatedAt": 1_765_400_000_u64,
    }))
    .unwrap();
    let (rebuilt, account_signature, native_signature) = listed.record("user_2abc").unwrap();
    assert_eq!(rebuilt, record);
    assert!(rebuilt.verify_account_signature(&account_signature));
    assert!(rebuilt.verify_native_signature(&native_signature.unwrap()));
    let (other_user, account_signature, _) = listed.record("user_other").unwrap();
    assert!(!other_user.verify_account_signature(&account_signature));

    let bundle: PhoneCallbackBundleWire = serde_json::from_value(serde_json::json!({
        "userId": "user_2abc", "username": null, "email": "a@b.c", "tier": "free",
        "expiresAt": 1_767_992_000_u64, "devicesUrl": "https://devices.nessa.page",
        "phoneToken": text(&v, &["phoneToken", "token"]),
    }))
    .unwrap();
    assert_eq!(bundle.user_id, "user_2abc");
    assert!(
        serde_json::from_value::<PhoneCallbackBundleWire>(serde_json::json!({
            "userId": "u", "username": null, "email": null, "tier": "free", "expiresAt": 1,
            "devicesUrl": "https://x.dev", "phoneToken": "t", "extra": 1,
        }))
        .is_err()
    );
}

#[test]
fn spec_ndev_011_released_defaults_name_the_devices_service() {
    let released = NessaCloudDefaults::released();
    assert_eq!(released.devices_url.scheme(), "https");
    assert_eq!(released.devices_url.path(), "/");
    assert!(!released.devices_origin().ends_with('/'));
    let without_devices = br#"{"webUrl":"https://a.b","hooksUrl":"https://c.d","issuerPublicKey":"8a88e3dd7409f195fd52db2d3cba5d72ca6709bf1d94121bf3748801b40f6f5c"}"#;
    assert_eq!(
        NessaCloudDefaults::parse(without_devices),
        Err(DefaultsProblem::Malformed)
    );
    let local = br#"{"webUrl":"http://localhost:3000","hooksUrl":"https://c.d","devicesUrl":"http://127.0.0.1:8787","pagesUrl":"http://localhost:8788","issuerPublicKey":"8a88e3dd7409f195fd52db2d3cba5d72ca6709bf1d94121bf3748801b40f6f5c"}"#;
    let parsed = NessaCloudDefaults::parse(local).unwrap();
    assert_eq!(parsed.devices_origin(), "http://127.0.0.1:8787");
    assert_eq!(
        parse_service_base("http://devices.example.com"),
        Err(DefaultsProblem::Url)
    );
    let bad_key = br#"{"webUrl":"https://a.b","hooksUrl":"https://c.d","devicesUrl":"https://e.f","pagesUrl":"https://g.h","issuerPublicKey":"zz"}"#;
    assert_eq!(
        NessaCloudDefaults::parse(bad_key),
        Err(DefaultsProblem::IssuerKey)
    );
}

#[test]
fn spec_ndev_064_the_statement_binds_each_of_its_parts() {
    let message = DeviceIntroductionMessage {
        native_key: [1; 32],
        device_key: [2; 32],
        attempt: [3; 16],
        issued_at_ms: 4,
        account: "ab",
        device: "c",
        sign_in: "d",
        device_name: "iPhone",
        platform: "ios",
    };
    let others = [
        DeviceIntroductionMessage {
            native_key: [9; 32],
            ..message
        },
        DeviceIntroductionMessage {
            device_key: [9; 32],
            ..message
        },
        DeviceIntroductionMessage {
            attempt: [9; 16],
            ..message
        },
        DeviceIntroductionMessage {
            issued_at_ms: 5,
            ..message
        },
        DeviceIntroductionMessage {
            account: "a",
            device: "bc",
            ..message
        },
        DeviceIntroductionMessage {
            device: "cd",
            sign_in: "",
            ..message
        },
        DeviceIntroductionMessage {
            sign_in: "e",
            ..message
        },
        DeviceIntroductionMessage {
            device_name: "iPhone 2",
            ..message
        },
        DeviceIntroductionMessage {
            platform: "ipados",
            ..message
        },
    ];
    let signer = Ed25519KeyPair::from_seed_unchecked(&[7; 32]).unwrap();
    let signing: [u8; 32] = signer.public_key().as_ref().try_into().unwrap();
    let signature: [u8; 64] = signer
        .sign(&message.bytes().unwrap())
        .as_ref()
        .try_into()
        .unwrap();
    assert!(message.verify(&signing, &signature));
    for other in others {
        assert!(!other.verify(&signing, &signature), "{other:?}");
        assert_ne!(other.digest(), message.digest());
    }
}
