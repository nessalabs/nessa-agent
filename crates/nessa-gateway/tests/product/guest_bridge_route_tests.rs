use super::*;
use serde_json::json;

fn text(value: Value) -> String {
    value.to_string()
}

#[test]
fn spec_contract_020_the_window_cannot_send_session_or_guest_methods_or_the_bridge_ids() {
    for (id, method) in [
        ("nessa-l:1", "sessions.list"),
        ("w1", "connection.authenticate"),
        ("w2", "guests.refresh"),
        ("w3", "guests.dial"),
    ] {
        let frame = text(json!({"type": "req", "id": id, "method": method, "params": {}}));
        let refusal = refused_from_window(&frame).unwrap().to_wire_text().unwrap();
        let refusal: Value = serde_json::from_str(&refusal).unwrap();
        assert_eq!(refusal["id"], id);
        assert_eq!(refusal["error"]["code"], "invalid_request");
        assert_eq!(refusal["error"]["applied"], "no");
    }
    let ordinary =
        text(json!({"type": "req", "id": "w4", "method": "sessions.list", "params": {}}));
    assert!(refused_from_window(&ordinary).is_none());
}

#[test]
fn the_bridge_keeps_its_own_answers_and_tells_a_refused_refresh_apart() {
    let kept =
        text(json!({"type": "res", "id": "nessa-l:3", "ok": true, "payload": {"untilMs": 1}}));
    assert!(matches!(from_personal_gateway(&kept), Passage::Kept));
    let refused = text(json!({
        "type": "res", "id": "nessa-l:4", "ok": false,
        "error": {"code": "guest_ended", "message": "", "applied": "unknown"}
    }));
    assert!(matches!(
        from_personal_gateway(&refused),
        Passage::RefreshRefused
    ));
    let window =
        text(json!({"type": "res", "id": "w1", "ok": true, "payload": {"note": "nessa-l:"}}));
    assert!(matches!(from_personal_gateway(&window), Passage::Forward));
}

#[test]
fn a_termination_from_the_personal_gateway_never_reaches_the_window_as_its_own_code() {
    let terminated = |code: &str, retryable: bool| {
        text(json!({
            "type": "event", "event": "connection.ended",
            "payload": {"code": code, "retryable": retryable},
            "seq": 0, "stateVersion": 0
        }))
    };
    for (code, retryable, reason) in [
        (
            "credential_revoked",
            false,
            ConnectionCloseReason::GuestEnded,
        ),
        (
            "authorization_lost",
            false,
            ConnectionCloseReason::GuestEnded,
        ),
        (
            "authentication_failed",
            false,
            ConnectionCloseReason::GuestEnded,
        ),
        (
            "credential_expired",
            false,
            ConnectionCloseReason::GuestRetry,
        ),
        (
            "gateway_restarting",
            true,
            ConnectionCloseReason::GuestRetry,
        ),
        ("server_shutdown", false, ConnectionCloseReason::GuestRetry),
    ] {
        match from_personal_gateway(&terminated(code, retryable)) {
            Passage::Close(found) => assert_eq!(found, reason, "{code}"),
            _ => panic!("{code} was not a close"),
        }
    }
    match from_personal_gateway(&terminated("credential_revoked", true)) {
        Passage::Close(found) => assert_eq!(found, ConnectionCloseReason::GuestRetry),
        _ => panic!("a malformed termination was not a close"),
    }
}

#[tokio::test]
async fn a_bridge_replaced_while_it_dials_or_authenticates_stops_before_it_reaches_the_personal_gateway(
) {
    let (end, mut ended) = watch::channel(None);
    let reached = std::sync::atomic::AtomicBool::new(false);
    let work = async {
        std::future::pending::<()>().await;
        reached.store(true, std::sync::atomic::Ordering::SeqCst);
        Ok::<(), ConnectionCloseReason>(())
    };
    end.send(Some(BridgeEnd::Replaced)).unwrap();
    assert_eq!(
        unless_ended(&mut ended, work).await,
        Err(ConnectionCloseReason::GuestEnded)
    );
    assert!(!reached.load(std::sync::atomic::Ordering::SeqCst));
}

#[tokio::test]
async fn a_lease_end_closes_the_bridge_by_its_cause() {
    for (end, reason) in [
        (BridgeEnd::RefreshRefused, ConnectionCloseReason::GuestRetry),
        (BridgeEnd::Replaced, ConnectionCloseReason::GuestEnded),
        (
            BridgeEnd::HungUp {
                by: nessa_auth::domain::PrincipalId::new("kai").unwrap(),
            },
            ConnectionCloseReason::GuestEnded,
        ),
        (BridgeEnd::Unlinked, ConnectionCloseReason::GuestEnded),
    ] {
        let (sender, mut ended) = watch::channel(None);
        sender.send(Some(end)).unwrap();
        assert_eq!(lease_end(&mut ended).await, reason);
    }
    let (sender, mut ended) = watch::channel(None::<BridgeEnd>);
    drop(sender);
    assert_eq!(
        lease_end(&mut ended).await,
        ConnectionCloseReason::GuestEnded
    );
}

#[tokio::test]
async fn a_dial_that_is_already_done_is_kept_while_the_lease_holds() {
    let (_end, mut ended) = watch::channel(None);
    assert_eq!(
        unless_ended(&mut ended, async { Ok::<u8, ConnectionCloseReason>(7) }).await,
        Ok(7)
    );
}
