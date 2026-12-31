use super::cell_worker::CellWorker;
use super::host::{hex, id};
use super::ports::{compact_and_prune, DocCheckpoints, DocPorts, Receipt, VersionRefusal};
use super::service::Slot;
use super::session::Session;
use crate::domain::{
    CheckpointPolicy, CheckpointRecord, ConnectionEnd, DocId, DocRefusal, LeaseEpoch, PersonId,
    Request,
};
use nessa_docs_core::admission::{
    CHANGE_PER_DOCUMENT, MAX_CONNECTIONS, MAX_NEW_OUTSIDE_WRITERS, MAX_OUTSIDE_SHOWN,
    MAX_PRESENCE_BYTES, MAX_WAITING_EVENTS, STATE_PER_DOCUMENT,
};
use nessa_docs_core::version_ledger::OwedFull;
use nessa_sync::shared_log::application::Asked;
use nessa_sync::shared_log::domain::{Id, Limits};
use std::sync::Arc;

impl From<OwedFull> for DocRefusal {
    fn from(OwedFull: OwedFull) -> Self {
        Self::Unavailable
    }
}

impl From<VersionRefusal> for DocRefusal {
    fn from(refusal: VersionRefusal) -> Self {
        match refusal {
            VersionRefusal::Gone => Self::NotFound,
            VersionRefusal::NotADocument => Self::NotADocument,
            VersionRefusal::NoRoom(room) => Self::NoRoom(room),
            VersionRefusal::MovedOn | VersionRefusal::Unavailable => Self::Unavailable,
        }
    }
}

pub(super) async fn receipt(
    ports: &DocPorts,
    doc: &DocId,
    person: &PersonId,
    request: &Request,
) -> Result<Option<Receipt>, DocRefusal> {
    let receipt = ports.log.receipt(doc, person, &request.id).await;
    let receipt = receipt.map_err(|error| {
        tracing::warn!(%doc, ?error, "a save's receipt could not be read");
        DocRefusal::Unavailable
    })?;
    let named = id(request.id.as_str())?;
    let digest = asked_by(person, request, &named).digest();
    match receipt {
        Some(receipt) if receipt.ask != hex(&digest) => Err(DocRefusal::RequestConflict),
        receipt => Ok(receipt),
    }
}

pub(super) fn asked_by<'a>(
    person: &'a PersonId,
    request: &'a Request,
    named: &'a Id,
) -> Asked<'a, PersonId> {
    Asked {
        person,
        request: named,
        what: request.ask.as_bytes(),
    }
}

pub(super) fn session_limits(document_bytes: usize) -> Limits {
    Limits {
        content_bytes: document_bytes,
        state_bytes: document_bytes.saturating_mul(STATE_PER_DOCUMENT),
        change_bytes: document_bytes.saturating_mul(CHANGE_PER_DOCUMENT),
        connections: MAX_CONNECTIONS,
        waiting_events: MAX_WAITING_EVENTS,
        presence_bytes: MAX_PRESENCE_BYTES,
        new_outside_writers: MAX_NEW_OUTSIDE_WRITERS,
        shown_outside: MAX_OUTSIDE_SHOWN,
    }
}

#[derive(Clone, Default)]
pub(super) struct RoomRuntime {
    pub(super) worker: Option<Arc<CellWorker>>,
    pub(super) checkpoints: Option<Arc<dyn DocCheckpoints>>,
    pub(super) checkpoint_policy: CheckpointPolicy,
}

impl RoomRuntime {
    pub(super) async fn claim_room(&self, doc: &DocId) -> Result<Option<LeaseEpoch>, DocRefusal> {
        let Some(worker) = &self.worker else {
            return Ok(None);
        };
        worker
            .claim_room(doc)
            .await
            .map(|grant| Some(grant.epoch()))
            .map_err(|error| {
                tracing::warn!(%doc, ?error, "live_docs room lease claim rejected");
                DocRefusal::Unavailable
            })
    }

    pub(super) async fn release_room_epoch(&self, doc: &DocId, epoch: Option<LeaseEpoch>) {
        let Some(worker) = &self.worker else {
            return;
        };
        let released = match epoch {
            Some(epoch) => worker.release_room_epoch(doc, epoch).await,
            None => worker.release_room(doc).await,
        };
        if let Err(error) = released {
            tracing::warn!(%doc, ?epoch, ?error, "live_docs room lease release failed");
        }
    }

    pub(super) fn checkpoint_tracker(&self) -> CheckpointTracker {
        CheckpointTracker {
            checkpoints: self.checkpoints.clone(),
            policy: self.checkpoint_policy,
            edits_since_checkpoint: 0,
            last_checkpoint_seq: 0,
        }
    }
}

pub(super) struct CheckpointTracker {
    checkpoints: Option<Arc<dyn DocCheckpoints>>,
    policy: CheckpointPolicy,
    edits_since_checkpoint: usize,
    last_checkpoint_seq: u64,
}

impl CheckpointTracker {
    pub(super) fn note_edit(&mut self) {
        self.edits_since_checkpoint = self.edits_since_checkpoint.saturating_add(1);
    }

    pub(super) fn should_checkpoint(&self, force: bool, seq: u64) -> bool {
        self.checkpoints.is_some()
            && seq > 0
            && seq > self.last_checkpoint_seq
            && (force || self.policy.should_checkpoint(self.edits_since_checkpoint))
    }

    pub(super) async fn write_snapshot(&mut self, doc: &DocId, seq: u64, snapshot: Vec<u8>) {
        let Some(checkpoints) = self.checkpoints.clone() else {
            return;
        };
        let record = match CheckpointRecord::new(seq, snapshot) {
            Ok(record) => record,
            Err(error) => {
                tracing::warn!(%doc, seq, ?error, "checkpoint record rejected");
                return;
            }
        };
        match compact_and_prune(checkpoints.as_ref(), doc, &record, self.policy).await {
            Ok(_) => {
                self.last_checkpoint_seq = seq;
                self.edits_since_checkpoint = 0;
            }
            Err(error) => {
                tracing::warn!(%doc, seq, ?error, "checkpoint compaction failed");
            }
        }
    }
}

struct PendingOpenLease<'a> {
    runtime: &'a RoomRuntime,
    doc: &'a DocId,
    epoch: Option<LeaseEpoch>,
}

impl Drop for PendingOpenLease<'_> {
    fn drop(&mut self) {
        if let (Some(worker), Some(epoch)) = (&self.runtime.worker, self.epoch) {
            worker.mark_releasing_epoch(self.doc, epoch);
        }
    }
}

pub(super) async fn opened<'a>(
    ports: &DocPorts,
    runtime: &RoomRuntime,
    doc: &DocId,
    slot: &Slot,
    session: &'a mut Option<Session>,
) -> Result<&'a mut Session, DocRefusal> {
    if session.as_mut().is_some_and(|open| open.ready().is_err()) {
        close(ports, runtime, doc, slot, session).await?;
    }
    match session {
        Some(open) => Ok(open),
        None => {
            let epoch = runtime.claim_room(doc).await?;
            let mut pending = PendingOpenLease {
                runtime,
                doc,
                epoch,
            };
            match Session::open(ports, runtime, doc, epoch).await {
                Ok(open) => {
                    pending.epoch = None;
                    Ok(session.insert(open))
                }
                Err(refusal) => {
                    runtime.release_room_epoch(doc, epoch).await;
                    pending.epoch = None;
                    if refusal == DocRefusal::NotFound {
                        forget(ports, doc, slot).await?;
                    }
                    Err(refusal)
                }
            }
        }
    }
}

pub(super) async fn close(
    ports: &DocPorts,
    runtime: &RoomRuntime,
    doc: &DocId,
    slot: &Slot,
    session: &mut Option<Session>,
) -> Result<(), DocRefusal> {
    let taken = session.take();
    let ended = if let Some(open) = taken {
        let epoch = open.lease_epoch();
        let ended = open.ended();
        runtime.release_room_epoch(doc, epoch).await;
        ended
    } else {
        None
    };
    match ended {
        None => Ok(()),
        Some(ConnectionEnd::Idle) => {
            slot.finished();
            slot.look_again(false);
            Ok(())
        }
        Some(ConnectionEnd::Removed) => {
            forget(ports, doc, slot).await?;
            Err(DocRefusal::NotFound)
        }
        Some(_) => {
            slot.look_again(true);
            Ok(())
        }
    }
}

pub(super) async fn forget(ports: &DocPorts, doc: &DocId, slot: &Slot) -> Result<(), DocRefusal> {
    slot.look_again(false);
    if let Err(error) = ports.log.drop_doc(doc).await {
        tracing::warn!(%doc, ?error, "a deleted document's log was not dropped");
        return Err(DocRefusal::Unavailable);
    }
    slot.finished();
    Ok(())
}
