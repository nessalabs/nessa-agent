use super::*;

fn listed_after_sign_in(
    devices: &[ListedDevice],
) -> Result<Vec<super::super::CloudGateway>, CloudFailure> {
    let fixture = signed_in();
    fixture.directory.answer(200, listing(devices));
    fixture.cloud.gateways()
}

#[test]
fn spec_ndev_130_a_gateway_record_that_holds_together_is_accepted() {
    let gateways = listed_after_sign_in(&[GatewayListing::default().listed()]).unwrap();
    assert_eq!(gateways.len(), 1);
    let gateway = &gateways[0];
    assert_eq!(
        encode_hex(&gateway.account_key()),
        text(&["publicKeys", "macAccountKey"])
    );
    assert_eq!(
        encode_hex(&gateway.native_key()),
        text(&["publicKeys", "macNativeKey"])
    );
    assert_eq!(gateway.name(), text(&["gatewayRecord", "name"]));
    assert_eq!(gateway.platform(), "macos");
    assert_eq!(gateway.relay(), Some("relay.nessalabs.ai:443"));
    assert_eq!(gateway.seq(), number(&["gatewayRecord", "seq"]));
    assert_eq!(gateway.updated_at_s(), 1_765_400_000);
}

#[test]
fn spec_ndev_131_the_vector_record_signatures_are_the_ones_accepted() {
    let listed = GatewayListing::default().listed();
    assert_eq!(
        listed.account_signature,
        text(&["gatewayRecord", "accountSignature"])
    );
    assert_eq!(
        listed.native_signature.as_deref(),
        Some(text(&["gatewayRecord", "nativeSignature"]).as_str())
    );
}

#[test]
fn spec_ndev_132_records_that_do_not_hold_together_are_dropped() {
    let exp = number(&["hooksAdmissionToken", "exp"]);
    let now_s = phone_now_ms() / 1000;
    let mut bad_native = GatewayListing::default().listed();
    bad_native.native_signature = Some(bad_native.account_signature.clone());
    let mut bad_account = GatewayListing::default().listed();
    bad_account.account_signature = bad_account.native_signature.clone().unwrap();
    let mut renamed = GatewayListing::default().listed();
    renamed.name = "Someone else’s Mac".to_owned();
    let mut no_native_signature = GatewayListing::default().listed();
    no_native_signature.native_signature = None;
    let mut no_relay = GatewayListing::default().listed();
    no_relay.relay = None;
    let cases = [
        (
            "forged attestation",
            GatewayListing {
                issuer: 0x09,
                ..GatewayListing::default()
            }
            .listed(),
        ),
        (
            "another account",
            GatewayListing {
                user_id: "user_other".to_owned(),
                attested_user: "user_other".to_owned(),
                ..GatewayListing::default()
            }
            .listed(),
        ),
        (
            "attested for another user",
            GatewayListing {
                attested_user: "user_other".to_owned(),
                ..GatewayListing::default()
            }
            .listed(),
        ),
        (
            "gateway key mismatch",
            GatewayListing {
                attested_key_seed: 0x12,
                ..GatewayListing::default()
            }
            .listed(),
        ),
        (
            "expired attestation",
            GatewayListing {
                attestation_exp: now_s,
                ..GatewayListing::default()
            }
            .listed(),
        ),
        (
            "not a gateway",
            GatewayListing {
                kind: DeviceKind::Phone,
                ..GatewayListing::default()
            }
            .listed(),
        ),
        ("bad native signature", bad_native),
        ("bad account signature", bad_account),
        ("changed after signing", renamed),
        ("no native signature", no_native_signature),
        ("no relay", no_relay),
    ];
    assert!(exp > now_s);
    for (case, listed) in cases {
        assert_eq!(listed_after_sign_in(&[listed]), Ok(Vec::new()), "{case}");
    }
}

#[test]
fn spec_ndev_133_a_dropped_record_does_not_hide_the_good_ones() {
    let good = GatewayListing::default().listed();
    let forged = GatewayListing {
        issuer: 0x09,
        account_seed: 0x13,
        attested_key_seed: 0x13,
        ..GatewayListing::default()
    }
    .listed();
    let gateways = listed_after_sign_in(&[forged, good]).unwrap();
    assert_eq!(gateways.len(), 1);
    assert_eq!(gateways[0].account_key(), key(0x11).public_key());
}

#[test]
fn spec_ndev_134_a_lower_sequence_than_one_seen_is_dropped() {
    let fixture = signed_in();
    let seq = number(&["gatewayRecord", "seq"]);
    let newer = GatewayListing {
        seq: seq + 10,
        ..GatewayListing::default()
    }
    .listed();
    fixture
        .directory
        .answer(200, listing(std::slice::from_ref(&newer)));
    assert_eq!(fixture.cloud.gateways().unwrap().len(), 1);
    fixture
        .directory
        .answer(200, listing(&[GatewayListing::default().listed()]));
    assert_eq!(fixture.cloud.gateways(), Ok(Vec::new()));
    fixture.directory.answer(200, listing(&[newer]));
    assert_eq!(fixture.cloud.gateways().unwrap()[0].seq(), seq + 10);
    let other_mac = GatewayListing {
        account_seed: 0x13,
        attested_key_seed: 0x13,
        native_seed: 0x23,
        ..GatewayListing::default()
    }
    .listed();
    fixture.directory.answer(200, listing(&[other_mac]));
    assert_eq!(fixture.cloud.gateways().unwrap()[0].seq(), seq);
}
