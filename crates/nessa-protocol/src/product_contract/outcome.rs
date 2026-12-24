//! The one projection of a close reason into what the client does next.
use nessa_product_values::shapes::ConnectionCloseReason;

/// What the client does next after a close. The wire reason stays
/// [`ConnectionCloseReason`]; this is the only projection of that reason, or of
/// a close that carried none. `retryable()` is not copied here.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConnectionOutcome {
    /// Try the same authorization again.
    Retryable,
    /// Stop. Do not retry this authorization.
    TerminalRevoke,
    /// The peer ended the session for good: the server shut down, or a
    /// bridged guest session ended. The authorization stays.
    TerminalShutdown,
    /// The protocol does not match. The authorization stays.
    TerminalProtocol,
}

/// Classify a close. `None` is a plain EOF: retryable, and not a revoke.
pub fn connection_outcome(reason: Option<ConnectionCloseReason>) -> ConnectionOutcome {
    match reason {
        None
        | Some(
            ConnectionCloseReason::HandshakeTimeout
            | ConnectionCloseReason::TemporaryUnavailable
            | ConnectionCloseReason::GatewayRestarting
            | ConnectionCloseReason::GatewayOverloaded
            | ConnectionCloseReason::TransportInterrupted
            | ConnectionCloseReason::GuestAway
            | ConnectionCloseReason::GuestRetry,
        ) => ConnectionOutcome::Retryable,
        Some(
            ConnectionCloseReason::AuthenticationFailed
            | ConnectionCloseReason::CredentialRevoked
            | ConnectionCloseReason::CredentialExpired
            | ConnectionCloseReason::AuthorizationLost,
        ) => ConnectionOutcome::TerminalRevoke,
        Some(ConnectionCloseReason::ServerShutdown | ConnectionCloseReason::GuestEnded) => {
            ConnectionOutcome::TerminalShutdown
        }
        Some(ConnectionCloseReason::ProtocolIncompatible) => ConnectionOutcome::TerminalProtocol,
    }
}

/// How a teammate's gateway closes a bridged guest session for a close the
/// personal gateway sent (`None`: it sent none). Unlike
/// [`connection_outcome`], an expired statement and a shutdown are worth
/// another statement, so they are `GuestRetry`.
pub fn bridged_close(code: Option<ConnectionCloseReason>) -> ConnectionCloseReason {
    match code {
        Some(
            ConnectionCloseReason::AuthenticationFailed
            | ConnectionCloseReason::CredentialRevoked
            | ConnectionCloseReason::AuthorizationLost
            | ConnectionCloseReason::ProtocolIncompatible
            | ConnectionCloseReason::GuestEnded,
        ) => ConnectionCloseReason::GuestEnded,
        Some(ConnectionCloseReason::GuestAway) => ConnectionCloseReason::GuestAway,
        None
        | Some(
            ConnectionCloseReason::CredentialExpired
            | ConnectionCloseReason::HandshakeTimeout
            | ConnectionCloseReason::TemporaryUnavailable
            | ConnectionCloseReason::GatewayRestarting
            | ConnectionCloseReason::GatewayOverloaded
            | ConnectionCloseReason::ServerShutdown
            | ConnectionCloseReason::TransportInterrupted
            | ConnectionCloseReason::GuestRetry,
        ) => ConnectionCloseReason::GuestRetry,
    }
}

#[cfg(test)]
mod tests {
    use super::{bridged_close, connection_outcome, ConnectionOutcome};
    use nessa_product_values::shapes::ConnectionCloseReason;

    #[test]
    fn connection_outcome_is_the_only_close_class() {
        assert_eq!(connection_outcome(None), ConnectionOutcome::Retryable);
        let cases = [
            (
                ConnectionCloseReason::AuthenticationFailed,
                ConnectionOutcome::TerminalRevoke,
            ),
            (
                ConnectionCloseReason::CredentialRevoked,
                ConnectionOutcome::TerminalRevoke,
            ),
            (
                ConnectionCloseReason::CredentialExpired,
                ConnectionOutcome::TerminalRevoke,
            ),
            (
                ConnectionCloseReason::AuthorizationLost,
                ConnectionOutcome::TerminalRevoke,
            ),
            (
                ConnectionCloseReason::ProtocolIncompatible,
                ConnectionOutcome::TerminalProtocol,
            ),
            (
                ConnectionCloseReason::HandshakeTimeout,
                ConnectionOutcome::Retryable,
            ),
            (
                ConnectionCloseReason::TemporaryUnavailable,
                ConnectionOutcome::Retryable,
            ),
            (
                ConnectionCloseReason::GatewayRestarting,
                ConnectionOutcome::Retryable,
            ),
            (
                ConnectionCloseReason::GatewayOverloaded,
                ConnectionOutcome::Retryable,
            ),
            (
                ConnectionCloseReason::ServerShutdown,
                ConnectionOutcome::TerminalShutdown,
            ),
            (
                ConnectionCloseReason::TransportInterrupted,
                ConnectionOutcome::Retryable,
            ),
            (
                ConnectionCloseReason::GuestAway,
                ConnectionOutcome::Retryable,
            ),
            (
                ConnectionCloseReason::GuestRetry,
                ConnectionOutcome::Retryable,
            ),
            (
                ConnectionCloseReason::GuestEnded,
                ConnectionOutcome::TerminalShutdown,
            ),
        ];
        for (reason, class) in cases {
            assert_eq!(connection_outcome(Some(reason)), class);
            assert_eq!(
                class == ConnectionOutcome::Retryable,
                reason.retryable(),
                "{reason:?} must not be retryable unless its class is"
            );
        }
    }

    #[test]
    fn a_bridge_retries_where_the_session_class_would_stop_for_a_lapsed_statement_or_shutdown() {
        for reason in [
            ConnectionCloseReason::CredentialExpired,
            ConnectionCloseReason::ServerShutdown,
        ] {
            assert_ne!(
                connection_outcome(Some(reason)),
                ConnectionOutcome::Retryable
            );
            assert_eq!(
                bridged_close(Some(reason)),
                ConnectionCloseReason::GuestRetry
            );
        }
        for reason in [
            ConnectionCloseReason::CredentialRevoked,
            ConnectionCloseReason::AuthorizationLost,
            ConnectionCloseReason::AuthenticationFailed,
        ] {
            assert_eq!(
                bridged_close(Some(reason)),
                ConnectionCloseReason::GuestEnded
            );
        }
        assert_eq!(bridged_close(None), ConnectionCloseReason::GuestRetry);
    }
}
