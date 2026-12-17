//! The slot page instances a connection has open (#2283, P3): the gateway's
//! half of docs/state/services/desktop/workspace/provider-slot.md, whose
//! `SentFromLivePage` and `SentToItsOwnIssue` hold because a call names an
//! instance, never an issue, and is admitted only while that instance is open.
//!
//! ```text
//! issue.slot ──▶ open(id, page)       one instance per read, at most 16 a connection
//! issue.slotCall ──▶ get(id) ──▶ the instance's own issue, source and grant
//! issue.slotClose, a moved source, an ended grant ──▶ close(id)
//! the connection ends ──▶ every instance with it
//! ```
use super::slots::SlotName;
use nessa_auth::domain::Owner;
use nessa_issues::domain::{IssueId, ProjectId};
use std::collections::VecDeque;

/// The most instances one connection holds; the oldest ends first.
pub const MAX_CONNECTION_PAGES: usize = 16;

/// What an instance was opened for, as the read that opened it saw it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OpenedPage {
    pub owner: Owner,
    pub project: ProjectId,
    pub issue: IssueId,
    pub slot: SlotName,
    pub source_version: u64,
    pub grant: String,
}

/// A connection's open instances, oldest first.
#[derive(Debug, Default)]
pub struct SlotPages {
    open: VecDeque<(String, OpenedPage)>,
}

impl SlotPages {
    /// Opens `id` for `page`, ending the oldest past the cap.
    pub fn open(&mut self, id: String, page: OpenedPage) {
        self.open.push_back((id, page));
        while self.open.len() > MAX_CONNECTION_PAGES {
            self.open.pop_front();
        }
    }

    pub fn get(&self, id: &str) -> Option<&OpenedPage> {
        self.open
            .iter()
            .find_map(|(open, page)| (open == id).then_some(page))
    }

    /// Ends `id`; one already ended, or never opened, changes nothing.
    pub fn close(&mut self, id: &str) {
        self.open.retain(|(open, _)| open != id);
    }

    pub fn len(&self) -> usize {
        self.open.len()
    }

    pub fn is_empty(&self) -> bool {
        self.open.is_empty()
    }
}
