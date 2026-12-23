use super::ports::{DocMerge, MergedDoc};
use nessa_docs_core::edits::Splice;
use nessa_sync::shared_log::application::{Inspected, Merge, MergeProblem, Merged};
use nessa_sync::shared_log::domain::{Growth, WriterId};
use std::sync::Arc;

pub struct HostedMerge(pub Arc<dyn DocMerge>);

pub struct HostedDoc(Box<dyn MergedDoc>);

pub struct WeighedSplice {
    splice: Splice,
    adds: Growth,
}

pub(super) fn weighed(merge: &dyn DocMerge, splices: &[Splice]) -> Vec<WeighedSplice> {
    let one = |splice: &Splice| WeighedSplice {
        splice: splice.clone(),
        adds: merge.adds(splice),
    };
    splices.iter().map(one).collect()
}

impl HostedDoc {
    pub(super) fn text(&self) -> String {
        self.0.text()
    }
}

impl Merge for HostedMerge {
    type Doc = HostedDoc;

    fn open(&self, writer: WriterId) -> Result<HostedDoc, MergeProblem> {
        self.0.open(writer).map(HostedDoc)
    }
}

impl Merged for HostedDoc {
    type Edit = WeighedSplice;

    fn content_bytes(&self) -> usize {
        self.0.text().len()
    }

    fn state(&self) -> Vec<u8> {
        self.0.state()
    }

    fn lacking(&self, have: Option<&[u8]>) -> Result<Vec<u8>, MergeProblem> {
        self.0.lacking(have)
    }

    fn missing_in(&self, other: &Self) -> Result<Option<Vec<u8>>, MergeProblem> {
        self.0.missing_in(&*other.0)
    }

    fn inspect(&self, change: &[u8]) -> Result<Inspected, MergeProblem> {
        self.0.inspect(change)
    }

    fn merge(&mut self, change: &[u8]) -> Result<Option<Vec<u8>>, MergeProblem> {
        self.0.merge(change)
    }

    fn edit(&mut self, edits: &[WeighedSplice]) -> Result<Option<Vec<u8>>, MergeProblem> {
        let splices: Vec<_> = edits.iter().map(|edit| edit.splice.clone()).collect();
        self.0.splice(&splices)
    }

    fn size_of(edits: &[WeighedSplice]) -> Growth {
        let add = |sum: Growth, edit: &WeighedSplice| Growth {
            content: sum.content.saturating_add(edit.adds.content),
            state: sum.state.saturating_add(edit.adds.state),
        };
        edits.iter().fold(Growth::default(), add)
    }

    fn same_content(&self, other: &Self) -> bool {
        self.text() == other.text()
    }
}
