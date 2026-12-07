use nessa_auth::domain::pairing::DeviceKey;
use nessa_client_core::retained::{GrantLiveSelection, ReadStop};
use nessa_sync::replication::domain::Scope;
use std::sync::{Arc, Mutex, PoisonError};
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
    slot: Arc<SlotState>,
    generation: Arc<ReadStop>,
}

impl Drop for LiveRecordView {
    fn drop(&mut self) {
        let mut held = self
            .slot
            .lease
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let Some(lease) = held
            .as_mut()
            .filter(|lease| Arc::ptr_eq(&lease.lifetime, &self.generation))
        else {
            return;
        };
        lease.holders -= 1;
        if lease.holders == 0 {
            lease.lifetime.stop();
            *held = None;
            self.slot.changed();
        }
    }
}

struct ViewLease {
    selected: PeerLiveRecordSelection,
    lifetime: Arc<ReadStop>,
    holders: usize,
}

struct SlotState {
    lease: Mutex<Option<ViewLease>>,
    changes: watch::Sender<u64>,
}

impl SlotState {
    fn changed(&self) {
        self.changes
            .send_modify(|revision| *revision = revision.wrapping_add(1));
    }
}

pub(super) struct LiveRecordSlot {
    enabled: bool,
    state: Arc<SlotState>,
}

impl LiveRecordSlot {
    pub(super) fn new(enabled: bool) -> Self {
        Self {
            enabled,
            state: Arc::new(SlotState {
                lease: Mutex::new(None),
                changes: watch::channel(0).0,
            }),
        }
    }

    pub(super) fn enabled(&self) -> bool {
        self.enabled
    }

    pub(super) fn changes(&self) -> watch::Receiver<u64> {
        self.state.changes.subscribe()
    }

    pub(super) fn hold(&self, selected: PeerLiveRecordSelection) -> Option<LiveRecordView> {
        if !self.enabled {
            return None;
        }
        let mut held = self
            .state
            .lease
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let generation = match held.as_mut() {
            Some(lease) if lease.selected == selected => {
                lease.holders = lease.holders.checked_add(1)?;
                lease.lifetime.clone()
            }
            Some(_) => return None,
            None => {
                let generation = ReadStop::new();
                *held = Some(ViewLease {
                    selected,
                    lifetime: generation.clone(),
                    holders: 1,
                });
                self.state.changed();
                generation
            }
        };
        Some(LiveRecordView {
            slot: self.state.clone(),
            generation,
        })
    }

    pub(super) fn selected(&self, peer: DeviceKey) -> Option<GrantLiveSelection> {
        let held = self
            .state
            .lease
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let lease = held.as_ref().filter(|lease| lease.selected.peer == peer)?;
        Some(GrantLiveSelection {
            scope: lease.selected.scope.clone(),
            lifetime: lease.lifetime.clone(),
        })
    }
}

#[cfg(test)]
#[path = "../../tests/live_record.rs"]
mod tests;
