use nessa_auth::domain::pairing::DeviceKey;
use nessa_client_core::retained::{GrantLiveSelection, ReadStop};
use nessa_sync::replication::domain::Scope;
use std::sync::{Arc, Mutex, PoisonError, Weak};
use tokio::sync::watch;

/// The exact peer and retained conversation chosen by an admitted view.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PeerLiveRecordSelection {
    /// The enrolled gateway whose retained cache serves the view.
    pub peer: DeviceKey,
    /// The authenticated scope of the displayed retained transcript.
    pub scope: Scope,
}

/// A view's share of the one live record slot.
pub struct LiveRecordView {
    _lease: Arc<ViewLease>,
}

struct ViewLease {
    selected: PeerLiveRecordSelection,
    lifetime: Arc<ReadStop>,
    changes: watch::Sender<u64>,
}

impl Drop for ViewLease {
    fn drop(&mut self) {
        self.lifetime.stop();
        self.changes
            .send_modify(|revision| *revision = revision.wrapping_add(1));
    }
}

pub(super) struct LiveRecordSlot {
    enabled: bool,
    lease: Mutex<Weak<ViewLease>>,
    changes: watch::Sender<u64>,
}

impl LiveRecordSlot {
    pub(super) fn new(enabled: bool) -> Self {
        Self {
            enabled,
            lease: Mutex::new(Weak::new()),
            changes: watch::channel(0).0,
        }
    }

    pub(super) fn enabled(&self) -> bool {
        self.enabled
    }

    pub(super) fn changes(&self) -> watch::Receiver<u64> {
        self.changes.subscribe()
    }

    pub(super) fn hold(&self, selected: PeerLiveRecordSelection) -> Option<LiveRecordView> {
        if !self.enabled {
            return None;
        }
        let mut slot = self.lease.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(lease) = slot.upgrade() {
            return (lease.selected == selected).then_some(LiveRecordView { _lease: lease });
        }
        let lease = Arc::new(ViewLease {
            selected,
            lifetime: ReadStop::new(),
            changes: self.changes.clone(),
        });
        *slot = Arc::downgrade(&lease);
        self.changes
            .send_modify(|revision| *revision = revision.wrapping_add(1));
        Some(LiveRecordView { _lease: lease })
    }

    pub(super) fn selected(&self, peer: DeviceKey) -> Option<GrantLiveSelection> {
        let lease = self
            .lease
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .upgrade()?;
        (lease.selected.peer == peer).then(|| GrantLiveSelection {
            scope: lease.selected.scope.clone(),
            lifetime: lease.lifetime.clone(),
        })
    }
}
