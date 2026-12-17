use super::slots::SlotName;
use nessa_auth::domain::Owner;
use nessa_issues::domain::{IssueId, ProjectId};
use std::collections::VecDeque;

pub const MAX_CONNECTION_PAGES: usize = 16;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OpenedPage {
    pub owner: Owner,
    pub project: ProjectId,
    pub issue: IssueId,
    pub slot: SlotName,
    pub source_version: u64,
    pub issue_version: u64,
    pub grant: String,
    pub version: String,
}

#[derive(Debug, PartialEq, Eq)]
pub struct PagesFull;

#[derive(Debug, Default)]
pub struct SlotPages {
    open: VecDeque<(String, OpenedPage)>,
    ended: bool,
}

impl SlotPages {
    pub fn open(&mut self, id: String, page: OpenedPage) -> Result<(), PagesFull> {
        if self.ended || self.open.len() >= MAX_CONNECTION_PAGES {
            return Err(PagesFull);
        }
        self.open.push_back((id, page));
        Ok(())
    }

    pub fn get(&self, id: &str) -> Option<&OpenedPage> {
        self.open
            .iter()
            .find_map(|(open, page)| (open == id).then_some(page))
    }

    pub fn close(&mut self, id: &str) {
        self.open.retain(|(open, _)| open != id);
    }

    pub fn end(&mut self) {
        self.ended = true;
        self.open.clear();
    }

    pub fn len(&self) -> usize {
        self.open.len()
    }

    pub fn is_empty(&self) -> bool {
        self.open.is_empty()
    }
}
