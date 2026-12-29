use crate::{
    application::DocCheckpoints,
    domain::{validate_checkpoint_doc_segment, CheckpointError, CheckpointRecord, DocId},
};
use async_trait::async_trait;
use std::{
    collections::{BTreeMap, HashMap},
    sync::{Mutex, PoisonError},
};

#[derive(Default)]
pub struct MemoryDocCheckpoints {
    docs: Mutex<HashMap<DocId, BTreeMap<u64, CheckpointRecord>>>,
}

#[async_trait]
impl DocCheckpoints for MemoryDocCheckpoints {
    async fn write_checkpoint(
        &self,
        doc: &DocId,
        record: &CheckpointRecord,
    ) -> Result<(), CheckpointError> {
        validate_checkpoint_doc_segment(doc)?;
        let mut docs = self.docs.lock().unwrap_or_else(PoisonError::into_inner);
        docs.entry(doc.clone())
            .or_default()
            .insert(record.seq(), record.clone());
        Ok(())
    }

    async fn latest_checkpoint(
        &self,
        doc: &DocId,
    ) -> Result<Option<CheckpointRecord>, CheckpointError> {
        validate_checkpoint_doc_segment(doc)?;
        let docs = self.docs.lock().unwrap_or_else(PoisonError::into_inner);
        Ok(docs
            .get(doc)
            .and_then(|map| map.values().next_back())
            .cloned())
    }

    async fn list_checkpoints(&self, doc: &DocId) -> Result<Vec<u64>, CheckpointError> {
        validate_checkpoint_doc_segment(doc)?;
        let docs = self.docs.lock().unwrap_or_else(PoisonError::into_inner);
        Ok(docs
            .get(doc)
            .map(|map| map.keys().copied().collect())
            .unwrap_or_default())
    }

    async fn prune_old(&self, doc: &DocId, keep_last: usize) -> Result<usize, CheckpointError> {
        validate_checkpoint_doc_segment(doc)?;
        if keep_last == 0 {
            return Err(CheckpointError::InvalidPolicy);
        }
        let mut docs = self.docs.lock().unwrap_or_else(PoisonError::into_inner);
        let Some(map) = docs.get_mut(doc) else {
            return Ok(0);
        };
        if map.len() <= keep_last {
            return Ok(0);
        }
        let delete_count = map.len() - keep_last;
        let to_remove: Vec<u64> = map.keys().take(delete_count).copied().collect();
        for seq in &to_remove {
            map.remove(seq);
        }
        Ok(to_remove.len())
    }
}
