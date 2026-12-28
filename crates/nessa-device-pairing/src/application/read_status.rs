use super::receivers::{PairingReceivers, ReceiverError, ReceiverRequest};
use nessa_auth_pairing::{
    application::pairing::DeviceConnectionProof, application::pairing::OwnerPhoneStore,
    application::pairing::PairingStore, application::pairing::PairingStoreError,
    domain::pairing::AttemptId, domain::pairing::AttemptOutcome, domain::pairing::InvitationId,
    domain::pairing::OwnerPhoneRequestId, domain::pairing::PairingPhase,
    domain::pairing::PairingRecord, domain::pairing::PublicIntent,
};
use nessa_auth_ports::application::ports::Clock;
use nessa_protocol::pairing::DevicePairingStatus;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeviceStatusError {
    Enrollment(PairingStoreError),
    Receiver(ReceiverError),
}

pub struct ReadDevicePairing<'a> {
    pub enrollments: &'a dyn PairingStore,
    pub receivers: &'a dyn PairingReceivers,
    pub clock: &'a dyn Clock,
}
impl ReadDevicePairing<'_> {
    pub fn execute(
        &self,
        id: InvitationId,
        attempt: AttemptId,
        device: &DeviceConnectionProof,
    ) -> Result<DevicePairingStatus, DeviceStatusError> {
        let enrollment = DeviceStatusError::Enrollment;
        self.enrollments
            .read_pairing(id)
            .map_err(enrollment)?
            .attempt_status(attempt, device.key())
            .map_err(|error| enrollment(PairingStoreError::Domain(error)))?;
        let record = self
            .enrollments
            .expire_pairing_if_due(id, self.clock)
            .map_err(enrollment)?;
        let outcome = record
            .attempt_status(attempt, device.key())
            .map_err(|error| enrollment(PairingStoreError::Domain(error)))?;
        if outcome == AttemptOutcome::Pending {
            return Ok(DevicePairingStatus::Pending);
        }
        if outcome != AttemptOutcome::Claimed {
            return Ok(DevicePairingStatus::Unclaimed {
                outcome,
                terminal: record.terminal().map(|(cause, _)| cause),
            });
        }
        claimed_status(record, self.receivers)
    }
}

pub struct ReadOwnerPhoneRecovery<'a> {
    pub originals: &'a dyn OwnerPhoneStore,
    pub receivers: &'a dyn PairingReceivers,
}
impl ReadOwnerPhoneRecovery<'_> {
    pub fn execute(
        &self,
        request: OwnerPhoneRequestId,
        digest: &[u8; 32],
        device: &DeviceConnectionProof,
    ) -> Result<(PublicIntent, DevicePairingStatus), DeviceStatusError> {
        let original = self
            .originals
            .recover_owner_phone_original(request, digest, device)
            .map_err(DeviceStatusError::Enrollment)?;
        let record = original.record().clone();
        let expected = (request, device.key(), *digest);
        if record.owner_phone_approval() != Some(expected) {
            return Err(DeviceStatusError::Receiver(ReceiverError::Conflict));
        }
        let attempt = AttemptId::new(*request.bytes());
        if record.claim_binding() != Some((attempt, device.key())) {
            return Err(DeviceStatusError::Receiver(ReceiverError::Conflict));
        }
        let public = PublicIntent::from_record(&record, attempt)
            .map_err(|error| DeviceStatusError::Enrollment(PairingStoreError::Domain(error)))?;
        claimed_status(record, self.receivers).map(|status| (public, status))
    }
}

pub(crate) fn claimed_status(
    record: PairingRecord,
    receivers: &dyn PairingReceivers,
) -> Result<DevicePairingStatus, DeviceStatusError> {
    if record.phase() != PairingPhase::Active {
        return Ok(DevicePairingStatus::Claimed(Box::new(record)));
    }
    let conflict = DeviceStatusError::Receiver(ReceiverError::Conflict);
    let request = ReceiverRequest::for_stage(&record).ok_or(conflict)?;
    let (receiver, paired_epoch) = record.receiver_binding().ok_or(conflict)?;
    let access_epoch = receivers
        .holding(&request, receiver, paired_epoch)
        .map_err(DeviceStatusError::Receiver)?
        .ok_or(DeviceStatusError::Receiver(ReceiverError::NotPaired))?;
    Ok(DevicePairingStatus::Active {
        access_epoch,
        record: Box::new(record),
        tunnel_secret: nessa_protocol::tunnel::TunnelSecret::new([0; 32]),
    })
}
