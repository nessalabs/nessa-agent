use super::*;
use nessa_device_pairing::alerts::application::DeviceToken;
use serde_json::json;

#[test]
fn spec_phonealerts_011_only_ids_go_to_nessa_cloud() {
    let alert = PhoneAlert {
        token: DeviceToken::new(&"AB".repeat(32)).unwrap(),
        service: PushService::Production,
        kind: AlertKind::NeedsYou,
        chat: Some("chat".to_owned()),
        thing: "chat/ask/1".to_owned(),
    };
    let sent = serde_json::to_value(asked(alert, "computer".to_owned())).unwrap();
    let wanted = json!({
        "token": "ab".repeat(32),
        "environment": "production",
        "kind": "needs_you",
        "computer": "computer",
        "chat": "chat",
        "thing": "chat/ask/1",
    });
    assert_eq!(sent, wanted);
}

#[test]
fn spec_phonealerts_012_what_nessa_cloud_answers_decides_what_follows() {
    let answered = |outcome: &str| told(json!({ "outcome": outcome }).to_string().as_bytes());
    assert_eq!(answered("sent"), Sent::Done);
    assert_eq!(answered("not_offered"), Sent::Done);
    assert_eq!(answered("phone_gone"), Sent::PhoneGone);
    assert_eq!(told(b"<html>"), Sent::Done);
}

#[test]
fn spec_phonealerts_012_only_what_can_get_better_is_tried_again() {
    let hour = Duration::from_secs(3600);
    let slow = CallProblem::SlowDown { retry_after: hour };
    assert_eq!(refused(slow), Sent::Later(hour));
    for passing in [
        CallProblem::NotReached,
        CallProblem::NoAnswer,
        CallProblem::Unavailable,
    ] {
        assert_eq!(refused(passing), Sent::Later(TRIES_AGAIN_AFTER));
    }
    for lasting in [CallProblem::SignInEnded, CallProblem::CannotBeSent] {
        assert_eq!(refused(lasting), Sent::Done);
    }
}
