//! An in-memory view registry.
//!
//! `push_state` keeps the document token. `commit_document` and
//! `reopen_all_views` mint a new one. The fake does not decide that a policy
//! change requires a close.

use std::collections::BTreeMap;

use super::{BrowserHostLifecycle, TabResidency};
use crate::identity::{DocumentToken, PolicyRevision, TabId};

#[derive(Debug)]
struct Slot {
    residency: TabResidency,
    document: DocumentToken,
    reopen: bool,
}

/// In-memory lifecycle host.
#[derive(Debug)]
pub struct FakeViewHost {
    tabs: BTreeMap<TabId, Slot>,
    applied: PolicyRevision,
    next_document: u64,
}

impl Default for FakeViewHost {
    fn default() -> Self {
        Self::new()
    }
}

impl FakeViewHost {
    /// An empty registry at revision zero.
    pub fn new() -> Self {
        Self {
            tabs: BTreeMap::new(),
            applied: PolicyRevision::new(0),
            next_document: 1,
        }
    }

    /// Insert `tab` at `residency` with a new document token.
    pub fn insert(&mut self, tab: TabId, residency: TabResidency) -> DocumentToken {
        let document = self.mint();
        self.tabs.insert(
            tab,
            Slot {
                residency,
                document,
                reopen: false,
            },
        );
        document
    }

    /// Mint a new document token when `tab` is live. Otherwise leave it.
    pub fn commit_document(&mut self, tab: TabId) -> Option<DocumentToken> {
        let live = self.tabs.get(&tab)?.residency == TabResidency::Live;
        if live {
            let document = self.mint();
            self.tabs.get_mut(&tab).expect("tab still present").document = document;
        }
        self.tabs.get(&tab).map(|slot| slot.document)
    }

    /// Record a `pushState`. The document token does not change.
    pub fn push_state(&mut self, tab: TabId) -> Option<DocumentToken> {
        self.tabs.get(&tab).map(|slot| slot.document)
    }

    fn mint(&mut self) -> DocumentToken {
        let token = DocumentToken::from_number(self.next_document);
        self.next_document += 1;
        token
    }
}

impl BrowserHostLifecycle for FakeViewHost {
    fn close_all_views(&mut self) {
        for slot in self.tabs.values_mut() {
            if slot.residency != TabResidency::Closed {
                slot.residency = TabResidency::Closed;
                slot.reopen = true;
            }
        }
    }

    fn reopen_all_views(&mut self) {
        let mut minted = Vec::new();
        for (tab, slot) in &self.tabs {
            if slot.reopen {
                minted.push(*tab);
            }
        }
        for tab in minted {
            let document = self.mint();
            let slot = self.tabs.get_mut(&tab).expect("tab still present");
            slot.residency = TabResidency::Live;
            slot.document = document;
            slot.reopen = false;
        }
    }

    fn apply_policy_revision(&mut self, revision: PolicyRevision) {
        self.applied = revision;
    }

    fn tab_state(&self, tab: TabId) -> Option<TabResidency> {
        self.tabs.get(&tab).map(|slot| slot.residency)
    }

    fn document_token(&self, tab: TabId) -> Option<DocumentToken> {
        self.tabs.get(&tab).map(|slot| slot.document)
    }

    fn applied_policy_revision(&self) -> PolicyRevision {
        self.applied
    }
}
