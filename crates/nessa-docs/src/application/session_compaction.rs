use super::Session;
use crate::application::host::{Fact, Typed};
use crate::application::ports::compact_and_prune;
use crate::domain::{CheckpointRecord, DocRefusal};
use nessa_docs_core::admission::copy_is_due;
use nessa_sync::shared_log::application::Merged;

impl Session {
    pub(super) async fn copy_when_due(&mut self) -> Result<(), DocRefusal> {
        let since = self.log.since_copy();
        if !copy_is_due(since.changes, since.bytes) || self.ledger.next_owed().is_some() {
            return Ok(());
        }
        self.keep_last_of_each_author();
        let fact = Fact {
            unversioned: self.unversioned.clone(),
            ..Fact::default()
        };
        self.log.save_copy(fact).await?;
        self.checkpoint_when_due(true).await;
        Ok(())
    }

    pub(super) async fn checkpoint_when_due(&mut self, force: bool) {
        let Some((checkpoints, policy)) = self.checkpoints.clone() else {
            return;
        };
        if !force && !policy.should_checkpoint(self.edits_since_checkpoint) {
            return;
        }
        let seq = self.log.place();
        if seq == 0 {
            return;
        }
        let Ok(doc) = self.document() else {
            return;
        };
        let state = doc.state();
        match CheckpointRecord::new(seq, state) {
            Ok(record) => {
                match compact_and_prune(checkpoints.as_ref(), &self.doc, &record, policy).await {
                    Ok(_) => {
                        self.edits_since_checkpoint = 0;
                    }
                    Err(error) => {
                        tracing::warn!(
                            doc = %self.doc,
                            seq,
                            ?error,
                            "live document checkpoint compaction failed"
                        );
                    }
                }
            }
            Err(error) => {
                tracing::warn!(
                    doc = %self.doc,
                    seq,
                    ?error,
                    "live document checkpoint could not be built"
                );
            }
        }
    }

    fn keep_last_of_each_author(&mut self) {
        let mut by_author: Vec<Typed> = Vec::new();
        for typed in std::mem::take(&mut self.unversioned) {
            match by_author.iter_mut().find(|one| one.author == typed.author) {
                Some(one) => one.seq = typed.seq,
                None => by_author.push(typed),
            }
        }
        by_author.sort_by_key(|typed| typed.seq);
        self.unversioned = by_author;
    }
}
