//! The one projection of a close reason into what the client does next.
use nessa_product_values::shapes::SessionCloseReason;

/// What the client does next after a close. The wire reason stays
/// [`SessionCloseReason`]; this is the only projection of that reason, or of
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
pub fn connection_outcome(reason: Option<SessionCloseReason>) -> ConnectionOutcome {
    match reason {
        None
        | Some(
            SessionCloseReason::HandshakeTimeout
            | SessionCloseReason::TemporaryUnavailable
            | SessionCloseReason::GatewayRestarting
            | SessionCloseReason::GatewayOverloaded
            | SessionCloseReason::TransportInterrupted
            | SessionCloseReason::GuestAway
            | SessionCloseReason::GuestRetry,
        ) => ConnectionOutcome::Retryable,
        Some(
            SessionCloseReason::AuthenticationFailed
            | SessionCloseReason::CredentialRevoked
            | SessionCloseReason::CredentialExpired
            | SessionCloseReason::AuthorizationLost,
        ) => ConnectionOutcome::TerminalRevoke,
        Some(SessionCloseReason::ServerShutdown | SessionCloseReason::GuestEnded) => {
            ConnectionOutcome::TerminalShutdown
        }
        Some(SessionCloseReason::ProtocolIncompatible) => ConnectionOutcome::TerminalProtocol,
    }
}

/// How a teammate's gateway closes a bridged guest session for a close the
/// personal gateway sent (`None`: it sent none). Unlike
/// [`connection_outcome`], an expired statement and a shutdown are worth
/// another statement, so they are `GuestRetry`.
pub fn bridged_close(code: Option<SessionCloseReason>) -> SessionCloseReason {
    match code {
        Some(
            SessionCloseReason::AuthenticationFailed
            | SessionCloseReason::CredentialRevoked
            | SessionCloseReason::AuthorizationLost
            | SessionCloseReason::ProtocolIncompatible
            | SessionCloseReason::GuestEnded,
        ) => SessionCloseReason::GuestEnded,
        Some(SessionCloseReason::GuestAway) => SessionCloseReason::GuestAway,
        None
        | Some(
            SessionCloseReason::CredentialExpired
            | SessionCloseReason::HandshakeTimeout
            | SessionCloseReason::TemporaryUnavailable
            | SessionCloseReason::GatewayRestarting
            | SessionCloseReason::GatewayOverloaded
            | SessionCloseReason::ServerShutdown
            | SessionCloseReason::TransportInterrupted
            | SessionCloseReason::GuestRetry,
        ) => SessionCloseReason::GuestRetry,
    }
}

#[cfg(test)]
mod tests {
    use super::{bridged_close, connection_outcome, ConnectionOutcome};
    use nessa_product_values::shapes::SessionCloseReason;

    #[test]
    fn connection_outcome_is_the_only_close_class() {
        assert_eq!(connection_outcome(None), ConnectionOutcome::Retryable);
        let cases = [
            (
                SessionCloseReason::AuthenticationFailed,
                ConnectionOutcome::TerminalRevoke,
            ),
            (
                SessionCloseReason::CredentialRevoked,
                ConnectionOutcome::TerminalRevoke,
            ),
            (
                SessionCloseReason::CredentialExpired,
                ConnectionOutcome::TerminalRevoke,
            ),
            (
                SessionCloseReason::AuthorizationLost,
                ConnectionOutcome::TerminalRevoke,
            ),
            (
                SessionCloseReason::ProtocolIncompatible,
                ConnectionOutcome::TerminalProtocol,
            ),
            (
                SessionCloseReason::HandshakeTimeout,
                ConnectionOutcome::Retryable,
            ),
            (
                SessionCloseReason::TemporaryUnavailable,
                ConnectionOutcome::Retryable,
            ),
            (
                SessionCloseReason::GatewayRestarting,
                ConnectionOutcome::Retryable,
            ),
            (
                SessionCloseReason::GatewayOverloaded,
                ConnectionOutcome::Retryable,
            ),
            (
                SessionCloseReason::ServerShutdown,
                ConnectionOutcome::TerminalShutdown,
            ),
            (
                SessionCloseReason::TransportInterrupted,
                ConnectionOutcome::Retryable,
            ),
            (SessionCloseReason::GuestAway, ConnectionOutcome::Retryable),
            (SessionCloseReason::GuestRetry, ConnectionOutcome::Retryable),
            (
                SessionCloseReason::GuestEnded,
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
            SessionCloseReason::CredentialExpired,
            SessionCloseReason::ServerShutdown,
        ] {
            assert_ne!(
                connection_outcome(Some(reason)),
                ConnectionOutcome::Retryable
            );
            assert_eq!(bridged_close(Some(reason)), SessionCloseReason::GuestRetry);
        }
        for reason in [
            SessionCloseReason::CredentialRevoked,
            SessionCloseReason::AuthorizationLost,
            SessionCloseReason::AuthenticationFailed,
        ] {
            assert_eq!(bridged_close(Some(reason)), SessionCloseReason::GuestEnded);
        }
        assert_eq!(bridged_close(None), SessionCloseReason::GuestRetry);
    }
}
