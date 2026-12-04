use super::*;
use serde_json::json;

fn text(value: Value) -> String {
    value.to_string()
}

#[test]
fn the_window_cannot_send_session_or_guest_methods_or_the_bridge_ids() {
    for (id, method) in [
        ("nessa-l:1", "conversation.list"),
        ("w1", "session.authenticate"),
        ("w2", "guest.refresh"),
        ("w3", "guest.dial"),
    ] {
        let frame = text(json!({"type": "req", "id": id, "method": method, "params": {}}));
        assert_eq!(from_window(&frame), Err(id.to_owned()));
    }
    let ordinary = text(json!({"type": "req", "id": "w4", "method": "conversation.list", "params": {}}));
    assert_eq!(from_window(&ordinary), Ok(()));
}

#[test]
fn the_bridge_keeps_its_own_answers_and_turns_a_refused_refresh_into_retry() {
    let kept = text(json!({"type": "res", "id": "nessa-l:3", "ok": true, "payload": {"untilMs": 1}}));
    assert!(matches!(from_personal_gateway(&kept), Passage::Kept));
    let refused = text(json!({
        "type": "res", "id": "nessa-l:4", "ok": false,
        "error": {"code": "guest_session_ended", "message": ""}
    }));
    assert!(matches!(
        from_personal_gateway(&refused),
        Passage::Close(SessionCloseReason::GuestRetry)
    ));
    let window = text(json!({"type": "res", "id": "w1", "ok": true, "payload": {"note": "nessa-l:"}}));
    assert!(matches!(from_personal_gateway(&window), Passage::Forward));
}

#[test]
fn a_termination_from_the_personal_gateway_never_reaches_the_window_as_its_own_code() {
    let terminated = |code: &str, retryable: bool| {
        text(json!({
            "type": "event", "event": "session.terminated",
            "payload": {"code": code, "retryable": retryable},
            "seq": 0, "stateVersion": 0
        }))
    };
    for (code, retryable, reason) in [
        ("credential_revoked", false, SessionCloseReason::GuestEnded),
        ("authorization_lost", false, SessionCloseReason::GuestEnded),
        ("authentication_failed", false, SessionCloseReason::GuestEnded),
        ("credential_expired", false, SessionCloseReason::GuestRetry),
        ("gateway_restarting", true, SessionCloseReason::GuestRetry),
        ("server_shutdown", false, SessionCloseReason::GuestRetry),
    ] {
        match from_personal_gateway(&terminated(code, retryable)) {
            Passage::Close(found) => assert_eq!(found, reason, "{code}"),
            _ => panic!("{code} was not a close"),
        }
    }
    match from_personal_gateway(&terminated("credential_revoked", true)) {
        Passage::Close(found) => assert_eq!(found, SessionCloseReason::GuestRetry),
        _ => panic!("a malformed termination was not a close"),
    }
}

#[test]
fn every_close_the_personal_gateway_can_send_maps_to_a_bridge_reason() {
    for reason in [
        SessionCloseReason::AuthenticationFailed,
        SessionCloseReason::CredentialRevoked,
        SessionCloseReason::CredentialExpired,
        SessionCloseReason::AuthorizationLost,
        SessionCloseReason::ProtocolIncompatible,
        SessionCloseReason::HandshakeTimeout,
        SessionCloseReason::TemporaryUnavailable,
        SessionCloseReason::GatewayRestarting,
        SessionCloseReason::GatewayOverloaded,
        SessionCloseReason::ServerShutdown,
        SessionCloseReason::TransportInterrupted,
        SessionCloseReason::GuestAway,
        SessionCloseReason::GuestRetry,
        SessionCloseReason::GuestEnded,
    ] {
        assert!(matches!(
            bridged_close(Some(reason)),
            SessionCloseReason::GuestAway
                | SessionCloseReason::GuestRetry
                | SessionCloseReason::GuestEnded
        ));
    }
    assert_eq!(bridged_close(None), SessionCloseReason::GuestRetry);
}
