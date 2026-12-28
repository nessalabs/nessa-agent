#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum StoreKind {
    CanonicalRecords,
    ConversationMetadata,
    ShareGrants,
    Channels,
    Issues,
    Notes,
    DriveToolAudit,
    EnvironmentAudit,
    ConversationAudit,
    PeerPairings,
    EnvironmentPeerPairings,
    WorkerEnrollments,
    EnvironmentGrants,
    RelayConfiguration,
    LeaseRecords,
    ArtifactHolds,
    Artifacts,
    DeviceCredentials,
    PeerCredentials,
    EnvironmentPeerCredentials,
    WorkerCredentials,
    ReceiverAccess,
    DeviceOutbox,
    EnvironmentOutbox,
    DeletionInventory,
}

impl StoreKind {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::CanonicalRecords => "canonical-records",
            Self::ConversationMetadata => "conversation-metadata",
            Self::ShareGrants => "share-grants",
            Self::Channels => "channels",
            Self::Issues => "issues",
            Self::Notes => "notes",
            Self::DriveToolAudit => "drive-tool-audit",
            Self::EnvironmentAudit => "environment-audit",
            Self::ConversationAudit => "conversation-audit",
            Self::PeerPairings => "peer-pairings",
            Self::EnvironmentPeerPairings => "environment-peer-pairings",
            Self::WorkerEnrollments => "worker-enrollments",
            Self::EnvironmentGrants => "environment-grants",
            Self::RelayConfiguration => "relay-configuration",
            Self::LeaseRecords => "lease-records",
            Self::ArtifactHolds => "artifact-holds",
            Self::Artifacts => "artifacts",
            Self::DeviceCredentials => "device-credentials",
            Self::PeerCredentials => "peer-credentials",
            Self::EnvironmentPeerCredentials => "environment-peer-credentials",
            Self::WorkerCredentials => "worker-credentials",
            Self::ReceiverAccess => "receiver-access",
            Self::DeviceOutbox => "device-outbox",
            Self::EnvironmentOutbox => "environment-outbox",
            Self::DeletionInventory => "deletion-inventory",
        }
    }

    pub const fn requires_every_row(self) -> bool {
        matches!(self, Self::DeviceOutbox | Self::EnvironmentOutbox)
    }

    pub fn parse(token: &str) -> Option<Self> {
        WRITER_INVENTORY
            .iter()
            .copied()
            .find(|kind| kind.as_str() == token)
    }
}

pub const WRITER_INVENTORY: &[StoreKind] = &[
    StoreKind::CanonicalRecords,
    StoreKind::ConversationMetadata,
    StoreKind::ShareGrants,
    StoreKind::Channels,
    StoreKind::Issues,
    StoreKind::Notes,
    StoreKind::DriveToolAudit,
    StoreKind::EnvironmentAudit,
    StoreKind::ConversationAudit,
    StoreKind::PeerPairings,
    StoreKind::EnvironmentPeerPairings,
    StoreKind::WorkerEnrollments,
    StoreKind::EnvironmentGrants,
    StoreKind::RelayConfiguration,
    StoreKind::LeaseRecords,
    StoreKind::ArtifactHolds,
    StoreKind::Artifacts,
    StoreKind::DeviceCredentials,
    StoreKind::PeerCredentials,
    StoreKind::EnvironmentPeerCredentials,
    StoreKind::WorkerCredentials,
    StoreKind::ReceiverAccess,
    StoreKind::DeviceOutbox,
    StoreKind::EnvironmentOutbox,
    StoreKind::DeletionInventory,
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_writer_inventory_names_both_outboxes() {
        assert_eq!(
            StoreKind::parse("device-outbox"),
            Some(StoreKind::DeviceOutbox)
        );
        assert_eq!(
            StoreKind::parse("environment-outbox"),
            Some(StoreKind::EnvironmentOutbox)
        );
        assert!(StoreKind::DeviceOutbox.requires_every_row());
        assert!(StoreKind::EnvironmentOutbox.requires_every_row());
        assert!(WRITER_INVENTORY
            .iter()
            .filter(|kind| !kind.requires_every_row())
            .all(|kind| !kind.as_str().contains("outbox")));
        assert_eq!(WRITER_INVENTORY.len(), 25);
        let mut ordered = WRITER_INVENTORY.to_vec();
        ordered.sort();
        ordered.dedup();
        assert_eq!(ordered.len(), WRITER_INVENTORY.len());
        for kind in WRITER_INVENTORY {
            match kind {
                StoreKind::CanonicalRecords
                | StoreKind::ConversationMetadata
                | StoreKind::ShareGrants
                | StoreKind::Channels
                | StoreKind::Issues
                | StoreKind::Notes
                | StoreKind::DriveToolAudit
                | StoreKind::EnvironmentAudit
                | StoreKind::ConversationAudit
                | StoreKind::PeerPairings
                | StoreKind::EnvironmentPeerPairings
                | StoreKind::WorkerEnrollments
                | StoreKind::EnvironmentGrants
                | StoreKind::RelayConfiguration
                | StoreKind::LeaseRecords
                | StoreKind::ArtifactHolds
                | StoreKind::Artifacts
                | StoreKind::DeviceCredentials
                | StoreKind::PeerCredentials
                | StoreKind::EnvironmentPeerCredentials
                | StoreKind::WorkerCredentials
                | StoreKind::ReceiverAccess
                | StoreKind::DeviceOutbox
                | StoreKind::EnvironmentOutbox
                | StoreKind::DeletionInventory => {}
            }
        }
    }
}
