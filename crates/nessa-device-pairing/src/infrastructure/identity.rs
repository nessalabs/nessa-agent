//! Restore audited native identity before opening enrollment or listener admission.
use nessa_auth::{
    adapters::pairing::{CryptoRng, NativeIdentity, PairingCryptoError, RngCore},
    application::{
        pairing::{
            GatewayKeyStore, PairingStore, PairingStoreError, PairingWorkerFault, PrivateStateError,
        },
        ports::Clock,
    },
    domain::AudienceId,
};
use nessa_protocol::pairing::socket::worker_fault;
use std::sync::Arc;

pub trait GatewayIdSource: Send + Sync {
    fn gateway_id(&self) -> Result<AudienceId, PairingStoreError>;
}

/// Startup preserves private publication/audit facts and unexpected worker faults.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GatewayIdentityError {
    /// Canonical registry or all-history first-publication admission refused.
    Registry(PairingStoreError),
    /// Private key/audit state refused, with physical publication meaning retained.
    PrivateState(PrivateStateError),
    /// Native seed generation or restoration refused.
    Crypto(PairingCryptoError),
    /// The actual owned startup closure terminated unexpectedly.
    WorkerFault(PairingWorkerFault),
}
/// Trusted composition startup; returns only an acknowledged, audited native key.
/// The closure owns registry/private-store locks through physical drain even if
/// its waiter is dropped.
pub async fn restore_gateway_identity<R: RngCore + CryptoRng + Send + 'static>(
    registry: Arc<dyn PairingStore>,
    gateway_id: Arc<dyn GatewayIdSource>,
    keys: Arc<dyn GatewayKeyStore>,
    clock: Arc<dyn Clock>,
    mut entropy: R,
) -> Result<NativeIdentity, GatewayIdentityError> {
    nessa_telemetry::blocking(move || {
        let gateway = gateway_id
            .gateway_id()
            .map_err(GatewayIdentityError::Registry)?;
        if let Some(key) = keys
            .restore_gateway_key(&gateway, clock.as_ref())
            .map_err(GatewayIdentityError::PrivateState)?
        {
            return NativeIdentity::restore(key).map_err(GatewayIdentityError::Crypto);
        }
        let identity =
            NativeIdentity::generate(&mut entropy).map_err(GatewayIdentityError::Crypto)?;
        registry
            .publish_first_gateway_key(keys.as_ref(), identity.key_material(), clock.as_ref())
            .map_err(GatewayIdentityError::Registry)?;
        Ok(identity)
    })
    .await
    .map_err(|error| GatewayIdentityError::WorkerFault(worker_fault(error)))?
}

#[cfg(any(test, feature = "test-support"))]
pub struct StaticGatewayIdSource {
    result: Result<AudienceId, PairingStoreError>,
}

#[cfg(any(test, feature = "test-support"))]
impl StaticGatewayIdSource {
    pub fn ok(gateway_id: AudienceId) -> Self {
        Self {
            result: Ok(gateway_id),
        }
    }

    pub fn failing(error: PairingStoreError) -> Self {
        Self { result: Err(error) }
    }
}

#[cfg(any(test, feature = "test-support"))]
impl GatewayIdSource for StaticGatewayIdSource {
    fn gateway_id(&self) -> Result<AudienceId, PairingStoreError> {
        self.result.clone()
    }
}

#[cfg(any(test, feature = "test-support"))]
pub fn assert_gateway_id_source_contract(source: &dyn GatewayIdSource, expected: &AudienceId) {
    let first = source
        .gateway_id()
        .expect("gateway id source must return the configured gateway id");
    let second = source
        .gateway_id()
        .expect("gateway id source must remain stable across repeated reads");
    assert_eq!(first, *expected);
    assert_eq!(second, first);
    assert!(!first.as_str().is_empty());
}

#[cfg(test)]
mod tests {
    use super::{
        assert_gateway_id_source_contract, restore_gateway_identity, GatewayIdentityError,
        StaticGatewayIdSource,
    };
    use nessa_auth::{
        adapters::pairing::OsEntropy,
        application::{
            pairing::{
                AttemptReservation, ConfirmedClaim, DeviceConnectionProof, GatewayKeyStore,
                NoReceiverCleanupProof, OwnerDecision, PairingAdmission, PairingStore,
                PairingStoreError, PrivateKeyMaterial, PrivateStateError, ReceiverOutcome,
                RuntimeEnd, StageOwnership,
            },
            ports::{Clock, PortFuture},
        },
        domain::{
            pairing::{AttemptFailure, AttemptId, ConsentIntent, InvitationId, PairingRecord},
            AudienceId, CredentialId,
        },
    };
    use std::sync::{
        atomic::{AtomicUsize, Ordering},
        Arc,
    };

    struct FixedClock;

    impl Clock for FixedClock {
        fn unix_milliseconds(&self) -> u64 {
            1_000
        }
    }

    #[derive(Default)]
    struct RecordingKeys {
        restore_calls: AtomicUsize,
        save_calls: AtomicUsize,
    }

    impl GatewayKeyStore for RecordingKeys {
        fn restore_gateway_key(
            &self,
            _gateway: &AudienceId,
            _clock: &dyn Clock,
        ) -> Result<Option<PrivateKeyMaterial>, PrivateStateError> {
            self.restore_calls.fetch_add(1, Ordering::SeqCst);
            Ok(None)
        }

        fn save_gateway_key(
            &self,
            _key: &PrivateKeyMaterial,
            _gateway: &AudienceId,
            _clock: &dyn Clock,
        ) -> Result<(), PrivateStateError> {
            self.save_calls.fetch_add(1, Ordering::SeqCst);
            Ok(())
        }
    }

    #[derive(Default)]
    struct RecordingRegistry {
        publish_calls: AtomicUsize,
    }

    impl PairingStore for RecordingRegistry {
        fn validate_same_person_owner(
            &self,
            _intent: &ConsentIntent,
        ) -> Result<(), PairingStoreError> {
            unreachable!("unexpected validate_same_person_owner call")
        }

        fn publish_first_gateway_key(
            &self,
            _keys: &dyn GatewayKeyStore,
            _key: &PrivateKeyMaterial,
            _clock: &dyn Clock,
        ) -> Result<(), PairingStoreError> {
            self.publish_calls.fetch_add(1, Ordering::SeqCst);
            Ok(())
        }

        fn acquire_stage(
            self: Arc<Self>,
            _id: InvitationId,
        ) -> Result<StageOwnership, PairingStoreError> {
            unreachable!("unexpected acquire_stage call")
        }

        fn finish_no_receiver(
            &self,
            _proof: &NoReceiverCleanupProof,
            _clock: &dyn Clock,
        ) -> Result<PairingRecord, PairingStoreError> {
            unreachable!("unexpected finish_no_receiver call")
        }

        fn pending_pairings(&self) -> Result<Box<[PairingRecord]>, PairingStoreError> {
            unreachable!("unexpected pending_pairings call")
        }

        fn expire_pairing_if_due(
            &self,
            _id: InvitationId,
            _clock: &dyn Clock,
        ) -> Result<PairingRecord, PairingStoreError> {
            unreachable!("unexpected expire_pairing_if_due call")
        }

        fn end_pairing(
            &self,
            _id: InvitationId,
            _cause: RuntimeEnd,
            _clock: &dyn Clock,
        ) -> Result<PairingRecord, PairingStoreError> {
            unreachable!("unexpected end_pairing call")
        }

        fn read_pairing(&self, _id: InvitationId) -> Result<PairingRecord, PairingStoreError> {
            unreachable!("unexpected read_pairing call")
        }

        fn create_pairing<'a>(
            &'a self,
            _record: &'a PairingRecord,
            _admission: &'a PairingAdmission,
            _clock: &'a dyn Clock,
        ) -> PortFuture<'a, PairingRecord, PairingStoreError> {
            unreachable!("unexpected create_pairing call")
        }

        fn decide_pairing<'a>(
            &'a self,
            _id: InvitationId,
            _decision: OwnerDecision,
            _admission: &'a PairingAdmission,
            _clock: &'a dyn Clock,
        ) -> PortFuture<'a, PairingRecord, PairingStoreError> {
            unreachable!("unexpected decide_pairing call")
        }

        fn reserve_attempt(
            &self,
            _id: InvitationId,
            _attempt: AttemptId,
            _device: &DeviceConnectionProof,
            _input: [u8; 32],
            _clock: &dyn Clock,
        ) -> Result<AttemptReservation, PairingStoreError> {
            unreachable!("unexpected reserve_attempt call")
        }

        fn confirm_claim(
            &self,
            _proof: &ConfirmedClaim,
            _clock: &dyn Clock,
        ) -> Result<PairingRecord, PairingStoreError> {
            unreachable!("unexpected confirm_claim call")
        }

        fn fail_attempt(
            &self,
            _id: InvitationId,
            _attempt: AttemptId,
            _device: &DeviceConnectionProof,
            _cause: AttemptFailure,
            _clock: &dyn Clock,
        ) -> Result<PairingRecord, PairingStoreError> {
            unreachable!("unexpected fail_attempt call")
        }

        fn stage_pairing(
            &self,
            _id: InvitationId,
            _credential: CredentialId,
            _request: AttemptId,
            _admission: &PairingAdmission,
            _clock: &dyn Clock,
        ) -> Result<PairingRecord, PairingStoreError> {
            unreachable!("unexpected stage_pairing call")
        }

        fn remember_receiver(
            &self,
            _id: InvitationId,
            _outcome: &ReceiverOutcome,
            _clock: &dyn Clock,
        ) -> Result<PairingRecord, PairingStoreError> {
            unreachable!("unexpected remember_receiver call")
        }

        fn publish_pairing(
            &self,
            _id: InvitationId,
            _admission: &PairingAdmission,
            _clock: &dyn Clock,
        ) -> Result<PairingRecord, PairingStoreError> {
            unreachable!("unexpected publish_pairing call")
        }

        fn finish_cleanup(
            &self,
            _id: InvitationId,
            _outcome: &ReceiverOutcome,
            _clock: &dyn Clock,
        ) -> Result<PairingRecord, PairingStoreError> {
            unreachable!("unexpected finish_cleanup call")
        }
    }

    #[test]
    fn static_gateway_id_source_satisfies_contract() {
        let expected = AudienceId::new("gateway:local-test").unwrap();
        let source = StaticGatewayIdSource::ok(expected.clone());
        assert_gateway_id_source_contract(&source, &expected);
    }

    #[tokio::test]
    async fn restore_gateway_identity_returns_registry_error_when_gateway_id_fails() {
        let registry = Arc::new(RecordingRegistry::default());
        let keys = Arc::new(RecordingKeys::default());
        let source = Arc::new(StaticGatewayIdSource::failing(
            PairingStoreError::Unavailable,
        ));
        let result = restore_gateway_identity(
            registry.clone(),
            source,
            keys.clone(),
            Arc::new(FixedClock),
            OsEntropy,
        )
        .await;
        assert_eq!(
            result.err(),
            Some(GatewayIdentityError::Registry(
                PairingStoreError::Unavailable
            ))
        );
        assert_eq!(keys.restore_calls.load(Ordering::SeqCst), 0);
        assert_eq!(keys.save_calls.load(Ordering::SeqCst), 0);
        assert_eq!(registry.publish_calls.load(Ordering::SeqCst), 0);
    }
}
