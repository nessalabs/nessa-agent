use super::session_termination;
use nessa_product_values::shapes::ConnectionCloseReason;
use nessa_product_values::shapes::ConnectionEnded;
use nessa_protocol::protocol::EventFrame;
use serde_json::json;

fn frame(payload: &serde_json::Value) -> EventFrame {
    EventFrame::push(
        nessa_product_values::events::CONNECTION_ENDED,
        payload,
        1,
        0,
    )
    .unwrap()
}

#[test]
fn probe_callback_panic_is_an_isolated_io_failure() {
    let result = super::guarded::<()>(None, || panic!("probe failed"));
    assert_eq!(result.unwrap_err().kind(), std::io::ErrorKind::Other);
}

#[test]
fn every_termination_reason_closes_and_a_malformed_one_does_not_queue() {
    for reason in [
        ConnectionCloseReason::AuthenticationFailed,
        ConnectionCloseReason::CredentialRevoked,
        ConnectionCloseReason::CredentialExpired,
        ConnectionCloseReason::AuthorizationLost,
        ConnectionCloseReason::ProtocolIncompatible,
        ConnectionCloseReason::HandshakeTimeout,
        ConnectionCloseReason::TemporaryUnavailable,
        ConnectionCloseReason::GatewayRestarting,
        ConnectionCloseReason::GatewayOverloaded,
        ConnectionCloseReason::ServerShutdown,
        ConnectionCloseReason::TransportInterrupted,
    ] {
        let event = frame(
            &serde_json::to_value(ConnectionEnded {
                code: reason,
                retryable: reason.retryable(),
                retry_after_ms: None,
            })
            .unwrap(),
        );
        let failure = session_termination(&event);
        assert_eq!(failure, Some(super::ProductFailure::Closed(Some(reason))));
        assert_eq!(
            failure.unwrap().connection_outcome(),
            Some(nessa_protocol::product_contract::connection_outcome(Some(
                reason
            )))
        );
    }
    let ordinary = EventFrame::push("artifact.changed", &json!({}), 1, 0).unwrap();
    assert_eq!(session_termination(&ordinary), None);
    assert_eq!(
        session_termination(&frame(
            &json!({"code":"credential_revoked","retryable":true})
        )),
        Some(super::ProductFailure::Protocol)
    );
    assert_eq!(
        session_termination(&frame(&json!({
            "code": "temporary_unavailable",
            "retryable": true,
            "retryAfterMs": 60_001
        }))),
        Some(super::ProductFailure::Protocol)
    );
    assert_eq!(
        super::ProductFailure::Closed(None).connection_outcome(),
        Some(nessa_protocol::product_contract::ConnectionOutcome::Retryable)
    );
    assert_eq!(super::ProductFailure::Protocol.connection_outcome(), None);
}
