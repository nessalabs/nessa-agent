use super::super::Registry;
use super::DeviceStore;
use super::{super::windows::catalogue_membership, projection::StoredPairing};
use nessa_auth::{
    application::dto::MembershipStateDto, application::dto::PrincipalKindDto,
    application::ports::Clock, application::ports::PortFuture, domain::MembershipId,
    domain::PrincipalId,
};
use nessa_auth_pairing::{
    application::pairing::admit_introduction, application::pairing::Introduced,
    application::pairing::IntroductionEvidence, application::pairing::IntroductionFailure,
    application::pairing::IntroductionOwner, application::pairing::IntroductionStore,
    application::pairing::PairingStoreError, application::pairing::VerifiedIntroduction,
    domain::pairing::validate_pairing_collection, domain::pairing::DeviceKey,
    domain::pairing::IntroductionRefusal, domain::pairing::PairingError,
    domain::pairing::PairingEvent, domain::pairing::PairingInitiator,
    domain::pairing::PairingPhase, domain::pairing::PairingRecord,
};

fn store(error: PairingError) -> IntroductionFailure {
    match error {
        PairingError::Capacity => IntroductionFailure::Refused(IntroductionRefusal::Busy),
        other => IntroductionFailure::Store(PairingStoreError::Domain(other)),
    }
}

fn unavailable() -> IntroductionFailure {
    IntroductionFailure::Refused(IntroductionRefusal::Unavailable)
}

fn single_owner(registry: &Registry) -> Result<IntroductionOwner, IntroductionFailure> {
    let owner_membership_id = registry
        .owner_membership_id
        .as_deref()
        .ok_or_else(unavailable)?;
    let owner = registry
        .memberships
        .iter()
        .find(|membership| {
            membership.id == owner_membership_id && membership.state == MembershipStateDto::Active
        })
        .ok_or_else(unavailable)?;
    let people = registry
        .principals
        .iter()
        .filter(|principal| principal.kind == PrincipalKindDto::Human)
        .filter(|principal| {
            registry.memberships.iter().any(|membership| {
                membership.principal_id == principal.id
                    && membership.organization_id == owner.organization_id
                    && membership.state == MembershipStateDto::Active
            })
        })
        .count();
    if people != 1 {
        return Err(unavailable());
    }
    let acting = catalogue_membership(registry).map_err(|_| unavailable())?;
    if acting.state != MembershipStateDto::Active || acting.organization_id != owner.organization_id
    {
        return Err(unavailable());
    }
    Ok(IntroductionOwner::new(
        PrincipalId::new(&acting.principal_id).map_err(|_| unavailable())?,
        MembershipId::new(&acting.id).map_err(|_| unavailable())?,
    ))
}

enum Prepared {
    Existing(PairingRecord),
    New {
        record: PairingRecord,
        next: Box<Registry>,
    },
}

impl DeviceStore {
    fn prepare_introduction(
        &self,
        current: &Registry,
        initial: &PairingRecord,
        device: DeviceKey,
        verified: &VerifiedIntroduction,
        now: u64,
    ) -> Result<Prepared, IntroductionFailure> {
        let owner = single_owner(current)?;
        let intent = initial.intent();
        if !initial.account_introduced()
            || initial.phase() != PairingPhase::Available
            || intent.owner() != owner.principal()
            || intent.membership() != owner.membership()
            || intent.audience().as_str() != current.gateway_id
            || intent.resource().id().as_str() != current.gateway_id
            || initial.created_at_ms() > now
            || now >= initial.expires_at_ms()
        {
            return Err(store(PairingError::Invalid));
        }
        let mut records = current
            .pairings
            .iter()
            .map(|entry| entry.restore(&current.transitions))
            .collect::<Result<Vec<_>, _>>()
            .map_err(store)?;
        if let Some(existing) = admit_introduction(&records, verified.phone_key(), device, now)
            .map_err(IntroductionFailure::Refused)?
        {
            return Ok(Prepared::Existing(existing));
        }
        let introduction = initial
            .transition(
                PairingEvent::introduce(
                    verified.attempt(),
                    device,
                    verified.account_introduction(),
                ),
                PairingInitiator::Device(device),
                now,
            )
            .map_err(store)?;
        self.file
            .config
            .validate_pairing_count(
                current
                    .pairings
                    .len()
                    .checked_add(1)
                    .ok_or(store(PairingError::Capacity))?,
            )
            .map_err(store)?;
        let record = introduction.after().clone();
        records.push(record.clone());
        validate_pairing_collection(&records).map_err(store)?;
        let entry =
            StoredPairing::new_account_introduced(initial, &introduction, &current.transitions)
                .map_err(store)?;
        let mut next = current.clone();
        next.pairings.push(entry);
        next.revision = next
            .revision
            .checked_add(1)
            .ok_or(store(PairingError::Capacity))?;
        Ok(Prepared::New {
            record,
            next: Box::new(next),
        })
    }
}

impl IntroductionStore for DeviceStore {
    fn introduction_owner(&self) -> Result<IntroductionOwner, IntroductionFailure> {
        let slot = self
            .file
            .registry()
            .map_err(|_| IntroductionFailure::Store(PairingStoreError::Unavailable))?;
        single_owner(
            slot.as_ref()
                .ok_or(IntroductionFailure::Store(PairingStoreError::Unavailable))?,
        )
    }

    fn introduce<'a>(
        &'a self,
        initial: &'a PairingRecord,
        device: DeviceKey,
        verified: &'a VerifiedIntroduction,
        evidence: &'a dyn IntroductionEvidence,
        clock: &'a dyn Clock,
    ) -> PortFuture<'a, Introduced, IntroductionFailure> {
        Box::pin(async move {
            let failed = IntroductionFailure::Store(PairingStoreError::Unavailable);
            let prepared = {
                let slot = self
                    .file
                    .waited_mutation_registry()
                    .await
                    .map_err(|_| failed)?;
                let current = slot.as_ref().ok_or(failed)?;
                self.prepare_introduction(
                    current,
                    initial,
                    device,
                    verified,
                    clock.unix_milliseconds(),
                )?
            };
            let audited = match prepared {
                Prepared::Existing(existing) => return Ok(Introduced::Existing(existing)),
                Prepared::New { record, .. } => record,
            };
            evidence
                .introduced(&audited)
                .await
                .map_err(|()| IntroductionFailure::Unaudited)?;
            let mut slot = self
                .file
                .waited_mutation_registry()
                .await
                .map_err(|_| failed)?;
            let current = slot.as_ref().ok_or(failed)?;
            let (record, next) = match self.prepare_introduction(
                current,
                initial,
                device,
                verified,
                clock.unix_milliseconds(),
            )? {
                Prepared::New { record, next } if record.id() == audited.id() => (record, *next),
                Prepared::Existing(existing) => return Ok(Introduced::Existing(existing)),
                Prepared::New { .. } => {
                    return Err(IntroductionFailure::Store(PairingStoreError::StaleRevision))
                }
            };
            self.file.persist(&next).map_err(|_| failed)?;
            let revision = next.revision;
            *slot = Some(next.clone());
            self.file.publish_snapshot(next).map_err(|_| failed)?;
            self.file.publish_revision(revision);
            Ok(Introduced::Created(record))
        })
    }
}
