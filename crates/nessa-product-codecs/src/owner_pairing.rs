use nessa_auth_pairing::{
    domain::pairing::ConsentClass, domain::pairing::PairingInitiator,
    domain::pairing::PairingPhase, domain::pairing::PairingRecord, domain::pairing::TerminalCause,
};
use nessa_auth_ports::domain::Grant;
use nessa_contract_machines::shapes::{
    PairingInitiator as WireInitiator, PairingInitiatorKind as InitiatorKind, PairingIntroduction,
    PairingOwnerPhase, PairingOwnerStatus, PairingReceiver, PairingTerminal, PairingTerminalCause,
};
use nessa_product_values::shapes::{ProductGrant, ProductResource};

pub fn product_grant(grant: &Grant) -> ProductGrant {
    ProductGrant {
        action: grant.action().as_str().to_owned(),
        resource: ProductResource {
            organization_id: grant.resource().organization_id().as_str().to_owned(),
            id: grant.resource().id().as_str().to_owned(),
        },
    }
}

pub fn owner_status(record: &PairingRecord) -> PairingOwnerStatus {
    let intent = record.intent();
    let grant = intent.grant();
    PairingOwnerStatus {
        same_person: matches!(
            intent.class(),
            ConsentClass::PeerRead | ConsentClass::PeerEnvironment
        )
        .then_some(intent.same_person()),
        invitation_id: *record.id().bytes(),
        consent_id: *intent.id().bytes(),
        generation: intent.generation(),
        class: intent.class().as_str().to_owned(),
        grant: product_grant(grant),
        created_at_ms: record.created_at_ms(),
        expires_at_ms: record.expires_at_ms(),
        phase: match record.phase() {
            PairingPhase::Available => PairingOwnerPhase::Available,
            PairingPhase::Claimed => PairingOwnerPhase::Claimed,
            PairingPhase::Approved => PairingOwnerPhase::Approved,
            PairingPhase::Staging => PairingOwnerPhase::Staging,
            PairingPhase::Active => PairingOwnerPhase::Active,
            PairingPhase::Terminal => PairingOwnerPhase::Terminal,
        },
        claimed_device_key: record.claim_binding().map(|(_, key)| *key.bytes()),
        introduction: record
            .introduction()
            .map(|introduction| PairingIntroduction {
                source: "nessaCloud".to_owned(),
                device_name: introduction.device_name().to_owned(),
                platform: introduction.platform().to_owned(),
                phone_key: introduction
                    .phone_key()
                    .iter()
                    .map(|byte| u64::from(*byte))
                    .collect(),
            }),
        credential_id: record.credential().map(|id| id.as_str().to_owned()),
        receiver: record
            .receiver_binding()
            .map(|(receiver, access_epoch)| PairingReceiver {
                receiver_id: receiver.as_str().to_owned(),
                access_epoch,
            }),
        terminal: record.terminal().map(|(cause, initiator)| PairingTerminal {
            cause: match cause {
                TerminalCause::CredentialRevoked => PairingTerminalCause::CredentialRevoked,
                TerminalCause::Denied => PairingTerminalCause::Denied,
                TerminalCause::Cancelled => PairingTerminalCause::Cancelled,
                TerminalCause::Expired => PairingTerminalCause::Expired,
                TerminalCause::Restarted => PairingTerminalCause::Restarted,
                TerminalCause::SignedOut => PairingTerminalCause::SignedOut,
            },
            initiator: match initiator {
                PairingInitiator::LocalOperator => of_kind(InitiatorKind::LocalOperator),
                PairingInitiator::System => of_kind(InitiatorKind::System),
                PairingInitiator::Principal(principal) => WireInitiator {
                    principal_id: Some(principal.as_str().to_owned()),
                    ..of_kind(InitiatorKind::Principal)
                },
                PairingInitiator::Device(key) => WireInitiator {
                    device_key: Some(*key.bytes()),
                    ..of_kind(InitiatorKind::Device)
                },
            },
        }),
        cleanup_pending: record.cleanup_pending(),
    }
}

fn of_kind(kind: InitiatorKind) -> WireInitiator {
    WireInitiator {
        kind,
        principal_id: None,
        device_key: None,
    }
}

#[cfg(test)]
#[path = "../tests/codecs/owner_pairing.rs"]
mod tests;
