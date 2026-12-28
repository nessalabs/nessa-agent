use nessa_cloud_client::{
    is_reach_of, DeviceCard, DeviceToken, Method, ReachClaim, ServiceAddress,
};
use nessa_cloud_contract::{DeviceReach, FinishSignInRequest, VECTORS};
use nessa_cloud_sealing::{
    from_text_32, request_statement, sign_as_device, to_text, RequestStatement,
};
use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::support::{key, seed, World};

fn devices() -> Value {
    serde_json::from_str::<Value>(VECTORS).unwrap()["devices"].take()
}

fn text<'a>(value: &'a Value, name: &str) -> &'a str {
    value[name].as_str().unwrap()
}

#[test]
fn spec_cloudcall_001_a_request_is_signed_as_the_contract_says() {
    let devices = devices();
    let signing = seed(2);
    let mut checked = 0;
    for case in devices["requests"].as_array().unwrap() {
        if case["expect"] != "good" {
            continue;
        }
        let request = &case["request"];
        let body_hash: [u8; 32] = Sha256::digest(text(&devices, "body")).into();
        let proof = text(request, "proof");
        let sent_at_ms = proof.split('.').next().unwrap().parse().unwrap();
        let statement = request_statement(RequestStatement {
            audience: ServiceAddress::read(text(request, "audience"))
                .unwrap()
                .as_str(),
            token: text(request, "token"),
            method: Method::Post.as_str(),
            target: text(request, "target"),
            sent_at_ms,
            body_hash: &body_hash,
        });
        assert_eq!(text(request, "method"), Method::Post.as_str());
        assert_eq!(
            proof,
            format!(
                "{sent_at_ms}.{}.{}",
                to_text(&body_hash),
                to_text(&sign_as_device(&signing, &statement))
            )
        );
        checked += 1;
    }
    assert!(checked >= 4);
}

#[test]
fn spec_cloudcall_001_a_token_is_read_as_the_contract_says() {
    let devices = devices();
    let first = &devices["requests"][0];
    let token = DeviceToken::read(text(&first["request"], "token")).unwrap();
    assert_eq!(token.device(), text(&first["row"], "device"));
    assert_eq!(token.sign_in(), text(&first["row"], "signIn"));
    assert_eq!(token.as_str(), text(&first["request"], "token"));
    assert!(!token.is_old(token.issued_at_ms() + 30 * 86_400_000 - 1));
    assert!(token.is_old(token.issued_at_ms() + 30 * 86_400_000));
    assert!(!format!("{token:?}").contains("eyJ"));
    let whole = token.as_str();
    for broken in [
        "",
        ".",
        &whole[1..],
        &whole[..whole.len() - 1],
        &whole.replace('.', ""),
        &format!("{whole}A"),
    ] {
        assert!(DeviceToken::read(broken).is_err(), "{broken}");
    }
}

#[test]
fn spec_cloudcall_001_a_token_names_nothing_that_is_no_id() {
    let named = |account: &str| {
        let claims = serde_json::json!({
            "account": account, "device": "device_1", "signIn": "signin_1", "issuedAtMs": 1
        });
        let claims = nessa_cloud_sealing::to_text(claims.to_string().as_bytes());
        DeviceToken::read(format!("{claims}.{}", "A".repeat(86)))
    };
    assert_eq!(named("account_1").unwrap().account(), "account_1");
    assert!(named(&"x".repeat(128)).is_ok());
    for broken in ["", " maya ", "ma\nya", &"x".repeat(129)] {
        assert!(named(broken).is_err(), "{broken:?}");
    }
}

fn card_of(shown: &FinishSignInRequest) -> DeviceCard {
    DeviceCard {
        device: shown.device.clone(),
        kind: shown.kind,
        name: shown.name.clone(),
        signing: from_text_32(&shown.signing).unwrap(),
        sealing: from_text_32(&shown.sealing).unwrap(),
    }
}

#[test]
fn spec_cloudcall_006_a_sign_in_is_promised_and_signed_as_the_contract_says() {
    let devices = devices();
    let shown: FinishSignInRequest =
        serde_json::from_value(devices["signIn"]["request"].clone()).unwrap();
    let card = card_of(&shown);
    let audience = ServiceAddress::read(text(&devices["signIn"], "audience")).unwrap();
    assert_eq!(card.promise(), text(&devices["signIn"], "promise"));
    let statement = card.statement(&audience, &shown.code);
    assert_eq!(
        to_text(&sign_as_device(&seed(2), &statement)),
        shown.signature
    );
}

#[tokio::test(start_paused = true)]
async fn spec_cloudcall_007_a_reach_is_signed_and_checked_as_the_contract_says() {
    let devices = devices();
    let case = &devices["reach"];
    let reach: DeviceReach = serde_json::from_value(case["value"].clone()).unwrap();
    let signing = from_text_32(text(case, "signing")).unwrap();
    let (account, device) = (text(case, "account"), text(case, "device"));
    assert!(is_reach_of(account, device, &signing, &reach));

    let world = World::new();
    let token = DeviceToken::read(text(&devices["requests"][0]["request"], "token")).unwrap();
    let sign_in = nessa_cloud_client::stand_in::StandInSignIn::new(token, key(2));
    let claim = ReachClaim {
        relay: &reach.relay,
        native_key: &from_text_32(&reach.native_key).unwrap(),
        sequence: reach.sequence,
    };
    let made = world.client.signed_in(sign_in).signed_reach(claim).await;
    assert_eq!(made.unwrap(), reach);

    assert!(!is_reach_of("account_other", device, &signing, &reach));
    assert!(!is_reach_of(account, "device_other", &signing, &reach));
    for changed in [
        DeviceReach {
            relay: "wss://relay.example/x".to_owned(),
            ..reach.clone()
        },
        DeviceReach {
            sequence: reach.sequence + 1,
            ..reach.clone()
        },
        DeviceReach {
            signature: "x".to_owned(),
            ..reach.clone()
        },
    ] {
        assert!(!is_reach_of(account, device, &signing, &changed));
    }
}
