use crate::application::{DocMerge, MergedDoc};
use nessa_docs_core::edits::Splice;
use nessa_sync::shared_log::application::{Inspected, Merge, MergeProblem, Merged};
use nessa_sync::shared_log::domain::{Growth, TextEdit, WriterId};
use nessa_sync::shared_log::infrastructure::{self as engine, YrsDoc};
use std::any::Any;

const TEXT: &str = "markdown";

pub struct YrsMerge;

struct Markdown(YrsDoc);

fn edit(splice: &Splice) -> TextEdit {
    TextEdit {
        text: TEXT.into(),
        at: splice.at,
        delete: splice.delete,
        insert: splice.insert.clone(),
    }
}

impl DocMerge for YrsMerge {
    fn open(&self, writer: WriterId) -> Result<Box<dyn MergedDoc>, MergeProblem> {
        let doc = engine::YrsMerge::new([TEXT]).open(writer)?;
        Ok(Box::new(Markdown(doc)))
    }

    fn adds(&self, splice: &Splice) -> Growth {
        YrsDoc::size_of(&[edit(splice)])
    }
}

impl MergedDoc for Markdown {
    fn text(&self) -> String {
        self.0.text(TEXT).unwrap_or_default()
    }

    fn state(&self) -> Vec<u8> {
        self.0.state()
    }

    fn lacking(&self, have: Option<&[u8]>) -> Result<Vec<u8>, MergeProblem> {
        self.0.lacking(have)
    }

    fn missing_in(&self, other: &dyn MergedDoc) -> Result<Option<Vec<u8>>, MergeProblem> {
        let other: &dyn Any = other;
        let other: &Self = other.downcast_ref().ok_or(MergeProblem::OtherContent)?;
        self.0.missing_in(&other.0)
    }

    fn inspect(&self, change: &[u8]) -> Result<Inspected, MergeProblem> {
        self.0.inspect(change)
    }

    fn merge(&mut self, change: &[u8]) -> Result<Option<Vec<u8>>, MergeProblem> {
        self.0.merge(change)
    }

    fn splice(&mut self, splices: &[Splice]) -> Result<Option<Vec<u8>>, MergeProblem> {
        self.0.edit(&splices.iter().map(edit).collect::<Vec<_>>())
    }
}
