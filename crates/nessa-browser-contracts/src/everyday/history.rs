//! The persisted back/forward list for one tab, including the entry it is on.
//!
//! The webview's session back and forward stay with the preview pane. This
//! list is the one a restart can restore. The pane does not keep it.

#[cfg(any(test, feature = "test-doubles"))]
use std::collections::BTreeMap;

use crate::caps::MAX_HISTORY_ENTRIES;
use crate::identity::TabId;
use crate::page::PageUrl;

/// The entries a tab can move through, and the one it is on.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HistoryStack {
    entries: Vec<PageUrl>,
    index: Option<u32>,
    omitted: usize,
}

impl HistoryStack {
    /// The entries, oldest first.
    pub fn entries(&self) -> &[PageUrl] {
        &self.entries
    }

    /// The current entry, or nothing when the stack is empty.
    pub fn index(&self) -> Option<u32> {
        self.index
    }

    /// Older entries dropped to keep the newest [`MAX_HISTORY_ENTRIES`].
    ///
    /// Zero means [`Self::entries`] is the whole persisted list.
    pub fn omitted(&self) -> usize {
        self.omitted
    }
}

/// One tab's history. The newest [`MAX_HISTORY_ENTRIES`] entries are kept.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct History {
    entries: Vec<PageUrl>,
    index: Option<usize>,
    omitted: usize,
}

impl History {
    /// The stack a restart kept: the entries, the one it was on, and how many
    /// older entries were already dropped. Entries past the cap are dropped
    /// again and counted.
    pub fn restore(entries: Vec<PageUrl>, index: Option<usize>, omitted: usize) -> Self {
        let mut omitted = omitted;
        let mut entries = entries;
        let mut index = index;
        if entries.len() > MAX_HISTORY_ENTRIES {
            let drop = entries.len() - MAX_HISTORY_ENTRIES;
            entries.drain(0..drop);
            omitted = omitted.saturating_add(drop);
            index = index.map(|index| index.saturating_sub(drop));
        }
        let index = if entries.is_empty() {
            None
        } else {
            Some(index.unwrap_or(entries.len() - 1).min(entries.len() - 1))
        };
        Self {
            entries,
            index,
            omitted,
        }
    }

    /// Append `page`, dropping any forward entries and the oldest past the cap.
    pub fn push(&mut self, page: PageUrl) {
        if let Some(index) = self.index {
            self.entries.truncate(index + 1);
        }
        self.entries.push(page);
        if self.entries.len() > MAX_HISTORY_ENTRIES {
            let drop = self.entries.len() - MAX_HISTORY_ENTRIES;
            self.entries.drain(0..drop);
            self.omitted += drop;
        }
        self.index = Some(self.entries.len() - 1);
    }

    /// Move to the previous entry.
    pub fn back(&mut self) -> Option<PageUrl> {
        let index = self.index?;
        if index == 0 {
            return None;
        }
        self.index = Some(index - 1);
        self.entries.get(index - 1).cloned()
    }

    /// Move to the next entry.
    pub fn forward(&mut self) -> Option<PageUrl> {
        let index = self.index?;
        let next = index + 1;
        let page = self.entries.get(next).cloned()?;
        self.index = Some(next);
        Some(page)
    }

    /// The stack and the current index.
    pub fn stack(&self) -> HistoryStack {
        HistoryStack {
            entries: self.entries.clone(),
            index: self
                .index
                .map(|index| u32::try_from(index).expect("history index fits in u32")),
            omitted: self.omitted,
        }
    }
}

/// The history of each tab.
pub trait HistoryStore: Send {
    /// Record `page` as the current entry of `tab`.
    fn push(&mut self, tab: TabId, page: PageUrl);

    /// Move `tab` back one entry.
    fn back(&mut self, tab: TabId) -> Option<PageUrl>;

    /// Move `tab` forward one entry.
    fn forward(&mut self, tab: TabId) -> Option<PageUrl>;

    /// The stack `tab` would show, including the current entry.
    fn stack(&self, tab: TabId) -> HistoryStack;
}

/// In-memory history. [`Self::snapshot`] is the bytes a restart would keep.
#[cfg(any(test, feature = "test-doubles"))]
#[derive(Clone, Debug, Default)]
pub struct FakeHistoryStore {
    tabs: BTreeMap<TabId, History>,
}

#[cfg(any(test, feature = "test-doubles"))]
impl FakeHistoryStore {
    /// An empty history.
    pub fn new() -> Self {
        Self::default()
    }

    /// The stacks a restart restores.
    pub fn snapshot(&self) -> Self {
        self.clone()
    }
}

#[cfg(any(test, feature = "test-doubles"))]
impl HistoryStore for FakeHistoryStore {
    fn push(&mut self, tab: TabId, page: PageUrl) {
        self.tabs.entry(tab).or_default().push(page);
    }

    fn back(&mut self, tab: TabId) -> Option<PageUrl> {
        self.tabs.get_mut(&tab)?.back()
    }

    fn forward(&mut self, tab: TabId) -> Option<PageUrl> {
        self.tabs.get_mut(&tab)?.forward()
    }

    fn stack(&self, tab: TabId) -> HistoryStack {
        self.tabs
            .get(&tab)
            .map(History::stack)
            .unwrap_or(HistoryStack {
                entries: Vec::new(),
                index: None,
                omitted: 0,
            })
    }
}
