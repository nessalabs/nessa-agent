use super::yrs_scan::{scan, ROOT};
use crate::application::{DocMerge, Inspected, MergeRefusal, MergedDoc};
use crate::domain::WriterId;
use nessa_docs_core::edits::Splice;
use std::panic::{catch_unwind, AssertUnwindSafe};
use yrs::block::ClientID;
use yrs::updates::decoder::Decode;
use yrs::updates::encoder::Encode;
use yrs::{
    Doc, GetString, OffsetKind, Options, ReadTxn, StateVector, Text, TextRef, Transact, Update,
};

const MAX_WRITERS_HELD: usize = 1 << 20;

pub struct YrsMerge;

impl DocMerge for YrsMerge {
    fn open(&self, writer: WriterId) -> Result<Box<dyn MergedDoc>, MergeRefusal> {
        let doc = Doc::with_options(Options {
            client_id: ClientID::new(u64::from(writer.get())),
            offset_kind: OffsetKind::Utf16,
            ..Options::default()
        });
        let text = doc.get_or_insert_text(ROOT);
        Ok(Box::new(YrsDoc { doc, text }))
    }
}

struct YrsDoc {
    doc: Doc,
    text: TextRef,
}

impl MergedDoc for YrsDoc {
    fn text(&self) -> String {
        self.text.get_string(&self.doc.transact())
    }

    fn state(&self) -> Vec<u8> {
        self.doc.transact().state_vector().encode_v1()
    }

    fn lacking(&self, have: Option<&[u8]>) -> Result<Vec<u8>, MergeRefusal> {
        let have = match have {
            Some(have) if have.len() > MAX_WRITERS_HELD => return Err(MergeRefusal::Malformed),
            Some(have) => {
                held(|| StateVector::decode_v1(have))?.map_err(|_| MergeRefusal::Malformed)?
            }
            None => StateVector::default(),
        };
        held(|| self.doc.transact().encode_state_as_update_v1(&have))
    }

    fn inspect(&self, change: &[u8]) -> Result<Inspected, MergeRefusal> {
        let state = self.doc.transact().state_vector();
        scan(change, |client| {
            state.get(&ClientID::new(u64::from(client)))
        })
    }

    fn merge(&mut self, change: &[u8]) -> Result<Option<Vec<u8>>, MergeRefusal> {
        self.inspect(change)?;
        held(|| {
            let update = Update::decode_v1(change).map_err(|_| MergeRefusal::Malformed)?;
            let mut txn = self.doc.transact_mut();
            txn.apply_update(update).map_err(|_| MergeRefusal::Broken)?;
            if txn.store().pending_update().is_some() || txn.store().pending_ds().is_some() {
                return Err(MergeRefusal::Broken);
            }
            Ok(added(&txn))
        })?
    }

    fn splice(&mut self, splices: &[Splice]) -> Result<Option<Vec<u8>>, MergeRefusal> {
        let mut now = self.text();
        held(|| {
            let mut txn = self.doc.transact_mut();
            for splice in splices {
                let at = units(&now[..splice.at])?;
                let delete = units(&now[splice.at..splice.at + splice.delete])?;
                if delete > 0 {
                    self.text.remove_range(&mut txn, at, delete);
                }
                if !splice.insert.is_empty() {
                    self.text.insert(&mut txn, at, &splice.insert);
                }
                splice.apply(&mut now);
            }
            Ok(added(&txn))
        })?
    }
}

fn added(txn: &yrs::TransactionMut<'_>) -> Option<Vec<u8>> {
    let changed = txn.before_state() != &txn.state_vector() || !txn.delete_set().is_empty();
    changed.then(|| txn.encode_update_v1())
}

fn units(text: &str) -> Result<u32, MergeRefusal> {
    u32::try_from(text.encode_utf16().count()).map_err(|_| MergeRefusal::Broken)
}

fn held<T>(step: impl FnOnce() -> T) -> Result<T, MergeRefusal> {
    catch_unwind(AssertUnwindSafe(step)).map_err(|_| MergeRefusal::Broken)
}
