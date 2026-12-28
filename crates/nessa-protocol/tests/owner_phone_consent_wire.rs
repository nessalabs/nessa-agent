use nessa_protocol::pairing::wire::{decode_reply, NativePairingReply};
use nessa_types::permissions::{OWNER_PHONE, PAIRED_READER};
use serde_json::{json, Value};
fn frame(class: &str, action: &str) -> Value {
    let mut value = json!({"kind":"status","status":{"stage":"approved","consent":{"public":{"invitation":vec![1;16],"attempt":vec![2;16],"consent":vec![3;16],"generation":1,"expiryMs":600000,"class":class},"audience":"gateway","organization":"org","resource":"gateway","action":action}}});
    if matches!(
        class,
        "peer-gateway-conversation-read" | "peer-gateway-environment-serve"
    ) {
        value["status"]["consent"]["public"]["samePerson"] = json!(false);
    }
    value
}
fn consent(value: &Value) -> nessa_auth_pairing::domain::pairing::DisclosedConsent {
    match decode_reply(&serde_json::to_vec(value).unwrap()).unwrap() {
        NativePairingReply::Status(status) => status.consent().unwrap().clone(),
        _ => panic!("expected protected consent"),
    }
}
fn additional() -> Vec<&'static str> {
    OWNER_PHONE[1..].to_vec()
}
#[test]
fn owner_phone_wire_requires_all_canonical_actions_in_order() {
    let mut valid = frame("gateway-owner-conversation-read-write", "sessions.history");
    valid["status"]["consent"]["additionalActions"] = json!(additional());
    let decoded = consent(&valid);
    assert_eq!(
        decoded
            .grants()
            .map(|g| g.action().as_str())
            .collect::<Vec<_>>(),
        [vec!["sessions.history"], additional()].concat()
    );
    for changed in [
        json!([]),
        json!(additional()[..additional().len() - 1]),
        json!(additional()[1..]),
        json!(additional().into_iter().rev().collect::<Vec<_>>()),
        json!([additional(), vec!["machines.manage"]].concat()),
    ] {
        let mut bad = valid.clone();
        bad["status"]["consent"]["additionalActions"] = changed;
        assert!(decode_reply(&serde_json::to_vec(&bad).unwrap()).is_err());
    }
    let mut omitted = valid.clone();
    omitted["status"]["consent"]
        .as_object_mut()
        .unwrap()
        .remove("additionalActions");
    assert!(decode_reply(&serde_json::to_vec(&omitted).unwrap()).is_err());
    let mut forged = valid.clone();
    forged["status"]["consent"]["additionalActions"] =
        json!([{"action":"sessions.change","resource":"foreign"},"machines.read"]);
    assert!(decode_reply(&serde_json::to_vec(&forged).unwrap()).is_err());
}
#[test]
fn device_and_peer_wire_carry_their_exact_actions_and_never_accept_widening() {
    for (class, actions) in [
        ("gateway-conversation-read", &PAIRED_READER[..]),
        ("peer-gateway-conversation-read", &PAIRED_READER[..]),
        ("peer-gateway-environment-serve", &["environment.serve"][..]),
    ] {
        let mut valid = frame(class, actions[0]);
        if actions.len() > 1 {
            valid["status"]["consent"]["additionalActions"] = json!(actions[1..]);
        }
        let decoded = consent(&valid);
        assert_eq!(
            decoded
                .grants()
                .map(|grant| grant.action().as_str())
                .collect::<Vec<_>>(),
            actions
        );
        let mut widened = valid.clone();
        widened["status"]["consent"]["additionalActions"] =
            json!([&actions[1..], &["sessions.change"]].concat());
        assert!(decode_reply(&serde_json::to_vec(&widened).unwrap()).is_err());
        if actions.len() > 1 {
            let mut narrowed = valid;
            narrowed["status"]["consent"]
                .as_object_mut()
                .unwrap()
                .remove("additionalActions");
            assert!(decode_reply(&serde_json::to_vec(&narrowed).unwrap()).is_err());
        }
    }
}
#[test]
fn foreign_public_scope_never_correlates_as_the_original_full_consent() {
    use nessa_auth_pairing::{
        domain::pairing::ConsentClass, domain::pairing::ConsentIntent,
        domain::pairing::ConsentIntentId,
    };
    use nessa_auth_ports::{
        domain::AudienceId, domain::MembershipId, domain::OrganizationId, domain::PrincipalId,
        domain::Resource, domain::ResourceId,
    };
    let expected = ConsentIntent::new(
        ConsentIntentId::new([3; 16]),
        1,
        AudienceId::new("gateway").unwrap(),
        PrincipalId::new("owner").unwrap(),
        MembershipId::new("member").unwrap(),
        Resource::new(
            OrganizationId::new("org").unwrap(),
            ResourceId::new("gateway").unwrap(),
        ),
        ConsentClass::OwnerPhoneReadWrite,
    )
    .unwrap();
    let mut valid = frame("gateway-owner-conversation-read-write", "sessions.history");
    valid["status"]["consent"]["additionalActions"] = json!(additional());
    assert!(consent(&valid).verify_intent(&expected).is_ok());
    for field in ["resource", "organization", "audience"] {
        let mut foreign = valid.clone();
        foreign["status"]["consent"][field] = json!("foreign");
        assert!(
            consent(&foreign).verify_intent(&expected).is_err(),
            "foreign {field}"
        );
    }
}
#[test]
fn protected_encoder_keeps_device_bytes_and_adds_only_the_peer_choice() {
    use nessa_auth_pairing::{
        domain::pairing::AttemptId, domain::pairing::ConsentClass, domain::pairing::ConsentIntent,
        domain::pairing::ConsentIntentId, domain::pairing::DeviceKey,
        domain::pairing::InvitationId, domain::pairing::PairingEvent,
        domain::pairing::PairingInitiator, domain::pairing::PairingPolicy,
        domain::pairing::PairingRecord,
    };
    use nessa_auth_ports::{
        domain::AudienceId, domain::MembershipId, domain::OrganizationId, domain::PrincipalId,
        domain::Resource, domain::ResourceId,
    };
    use nessa_protocol::pairing::{wire::encode_status, DevicePairingStatus};
    for class in [
        ConsentClass::DeviceRead,
        ConsentClass::PeerRead,
        ConsentClass::PeerEnvironment,
    ] {
        let intent = ConsentIntent::new(
            ConsentIntentId::new([3; 16]),
            1,
            AudienceId::new("gateway").unwrap(),
            PrincipalId::new("owner").unwrap(),
            MembershipId::new("member").unwrap(),
            Resource::new(
                OrganizationId::new("org").unwrap(),
                ResourceId::new("gateway").unwrap(),
            ),
            class,
        )
        .unwrap();
        let record = PairingRecord::new(
            InvitationId::new([1; 16]),
            intent,
            0,
            PairingPolicy::initial(),
        )
        .unwrap();
        let key = DeviceKey::new([4; 32]);
        let attempt = AttemptId::new([2; 16]);
        let reserved = record
            .transition(
                PairingEvent::reserve(attempt, key, [5; 32]),
                PairingInitiator::Device(key),
                1,
            )
            .unwrap()
            .after()
            .clone();
        let claimed = reserved
            .transition(
                PairingEvent::claim(attempt, key),
                PairingInitiator::Device(key),
                2,
            )
            .unwrap()
            .after()
            .clone();
        let public = nessa_auth_pairing::domain::pairing::PublicIntent::new(
            InvitationId::new([1; 16]),
            attempt,
            ConsentIntentId::new([3; 16]),
            1,
            claimed.expires_at_ms(),
            class,
        )
        .unwrap();
        let more: Vec<_> = claimed.intent().grants().skip(1).cloned().collect();
        let bytes =
            encode_status(public, &DevicePairingStatus::Claimed(Box::new(claimed))).unwrap();
        let a = serde_json::to_string(&vec![1; 16]).unwrap();
        let b = serde_json::to_string(&vec![2; 16]).unwrap();
        let c = serde_json::to_string(&vec![3; 16]).unwrap();
        let choice = if class.is_peer() {
            ",\"samePerson\":false"
        } else {
            ""
        };
        let more: Vec<_> = more.iter().map(|grant| grant.action().as_str()).collect();
        let more = if more.is_empty() {
            String::new()
        } else {
            format!(
                ",\"additionalActions\":{}",
                serde_json::to_string(&more).unwrap()
            )
        };
        let expected=format!("{{\"kind\":\"status\",\"status\":{{\"stage\":\"claimed\",\"consent\":{{\"public\":{{\"invitation\":{a},\"attempt\":{b},\"consent\":{c},\"generation\":1,\"expiryMs\":{},\"class\":\"{}\"{choice}}},\"audience\":\"gateway\",\"organization\":\"org\",\"resource\":\"gateway\",\"action\":\"{}\"{more}}}}}}}",public.expiry_ms(),class.as_str(),class.grant_action());
        assert_eq!(bytes, expected.into_bytes());
    }
}
