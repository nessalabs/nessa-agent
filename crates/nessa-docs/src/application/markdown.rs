use nessa_docs_core::edits::Splice;
use nessa_sync::shared_log::application::{MergeProblem, Merged};
use nessa_sync::shared_log::domain::TextEdit;
use nessa_sync::shared_log::infrastructure::{YrsDoc, YrsMerge};

const TEXT: &str = "markdown";

pub fn markdown_merge() -> YrsMerge {
    YrsMerge::new([TEXT])
}

pub(super) fn edits(splices: &[Splice]) -> Vec<TextEdit> {
    let edit = |splice: &Splice| TextEdit {
        text: TEXT.into(),
        at: splice.at,
        delete: splice.delete,
        insert: splice.insert.clone(),
    };
    splices.iter().map(edit).collect()
}

pub trait Markdown {
    fn markdown(&self) -> String;

    fn splice(&mut self, splices: &[Splice]) -> Result<Option<Vec<u8>>, MergeProblem>;
}

impl Markdown for YrsDoc {
    fn markdown(&self) -> String {
        self.text(TEXT).unwrap_or_default()
    }

    fn splice(&mut self, splices: &[Splice]) -> Result<Option<Vec<u8>>, MergeProblem> {
        self.edit(&edits(splices))
    }
}
