use nessa_auth::application::session::AuthenticatedSession;
use nessa_auth::domain::pairing::{PairingPhase, PairingRecord};
use nessa_contract_machines::shapes::PairingWaiting;
use nessa_device_pairing::application::OwnerError;
use nessa_device_pairing::infrastructure::PairingRuntimeError;
use nessa_product_codecs::owner_pairing::owner_status;

use super::pairing_waiting::WaitingRefusal;
use super::state::ProductRouteState;

pub(super) async fn waiting(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
) -> Result<(PairingWaiting, Option<u64>), WaitingRefusal> {
    let pairing = state
        .linking
        .commands
        .as_ref()
        .ok_or(WaitingRefusal::Stop)?;
    super::socket::admit_action(state, session, "pairing.pending")
        .await
        .map_err(waiting_admission)?;
    let mut records: Vec<_> = pairing
        .pending(session)
        .await
        .map_err(|error| waiting_refusal(&error))?
        .into_vec()
        .into_iter()
        .filter(|record| record.account_introduced() && record.phase() == PairingPhase::Claimed)
        .collect();
    records.sort_by_key(|record| (record.created_at_ms(), *record.id().bytes()));
    let expires = records.iter().map(PairingRecord::expires_at_ms).min();
    Ok((
        PairingWaiting {
            items: records.iter().map(owner_status).collect(),
        },
        expires,
    ))
}

pub(super) fn waiting_admission(code: &'static str) -> WaitingRefusal {
    if code == nessa_product_values::shapes::ConversationErrorCode::TemporarilyUnavailable.as_str()
    {
        WaitingRefusal::Retry
    } else {
        WaitingRefusal::Stop
    }
}

pub(super) fn waiting_refusal(error: &PairingRuntimeError) -> WaitingRefusal {
    match error {
        PairingRuntimeError::Owner(OwnerError::Authorization(error)) if error.is_momentary() => {
            WaitingRefusal::Retry
        }
        PairingRuntimeError::Owner(OwnerError::Authorization(_))
        | PairingRuntimeError::ShuttingDown => WaitingRefusal::Stop,
        _ => WaitingRefusal::Retry,
    }
}

#[cfg(test)]
mod tests {
    use nessa_auth::application::pairing::PairingStoreError;
    use nessa_auth::application::ports::AccessError;

    use super::*;

    fn authorization(error: AccessError) -> PairingRuntimeError {
        PairingRuntimeError::Owner(OwnerError::Authorization(error))
    }

    #[test]
    fn spec_ndev_060_a_passing_store_or_policy_failure_is_retried() {
        for error in [
            authorization(AccessError::Unavailable),
            authorization(AccessError::StaleRevision),
            PairingRuntimeError::Busy,
            PairingRuntimeError::Owner(OwnerError::Enrollment(PairingStoreError::StaleRevision)),
            PairingRuntimeError::Owner(OwnerError::Enrollment(PairingStoreError::Unavailable)),
        ] {
            assert_eq!(waiting_refusal(&error), WaitingRefusal::Retry, "{error:?}");
        }
    }

    #[test]
    fn spec_ndev_060_an_admission_that_could_not_be_verified_is_retried() {
        assert_eq!(
            waiting_admission("temporarily_unavailable"),
            WaitingRefusal::Retry
        );
    }

    #[test]
    fn spec_ndev_060_a_refused_admission_stops() {
        for code in ["unauthorized", "forbidden", "unknown_method"] {
            assert_eq!(waiting_admission(code), WaitingRefusal::Stop, "{code}");
        }
    }

    #[test]
    fn spec_ndev_060_a_standing_refusal_stops() {
        for error in [
            authorization(AccessError::Denied),
            authorization(AccessError::CredentialRevoked),
            authorization(AccessError::CredentialExpired),
            authorization(AccessError::InactiveMembership),
            authorization(AccessError::IdentityMismatch),
            authorization(AccessError::InvalidCredential),
            PairingRuntimeError::ShuttingDown,
        ] {
            assert_eq!(waiting_refusal(&error), WaitingRefusal::Stop, "{error:?}");
        }
    }
}
