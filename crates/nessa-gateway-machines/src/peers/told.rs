use nessa_contract_machines::shapes::{
    PeerGateway, PeerPhase as WirePhase, PeerSync as WireSync, PeerSyncState,
};
use nessa_peer_gateways::infrastructure::{PeerEntry, PeerPhase, PeerSync, SyncState};

pub(super) fn peer(entry: &PeerEntry, sync: Option<&PeerSync>) -> PeerGateway {
    let PeerEntry::Readable(record) = entry else {
        return PeerGateway {
            peer_key: *entry.key().bytes(),
            phase: WirePhase::Unreadable,
            address: None,
            relay: None,
            credential_id: None,
            receiver_id: None,
            sync: None,
        };
    };
    let (phase, credential_id, receiver_id) = match record.phase() {
        PeerPhase::Pending => (WirePhase::Pending, None, None),
        PeerPhase::Active {
            credential,
            receiver,
        } => (
            WirePhase::Active,
            Some(credential.as_str().to_owned()),
            Some(receiver.as_str().to_owned()),
        ),
        PeerPhase::Revoked => (WirePhase::Revoked, None, None),
    };
    PeerGateway {
        peer_key: *record.key().bytes(),
        phase,
        address: Some(record.address().to_string()),
        relay: record.relay().map(|relay| relay.as_str().to_owned()),
        credential_id,
        receiver_id,
        sync: sync.map(synced),
    }
}

fn synced(sync: &PeerSync) -> WireSync {
    WireSync {
        state: match sync.state {
            SyncState::Waiting => PeerSyncState::Waiting,
            SyncState::Synced => PeerSyncState::Synced,
            SyncState::Syncing => PeerSyncState::Syncing,
            SyncState::Unreachable => PeerSyncState::Unreachable,
            SyncState::Away => PeerSyncState::Away,
            SyncState::Failed => PeerSyncState::Failed,
            SyncState::Quota => PeerSyncState::Quota,
        },
        last_synced_at_ms: sync.last_synced_ms,
        conversations: sync.conversations,
    }
}
