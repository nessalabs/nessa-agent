//! The tab list published to an agent. A site in it has no query and no fragment.

use std::collections::BTreeSet;

use crate::caps::MAX_PUBLISHED_TABS;
use crate::identity::TabId;
use crate::page::PublishedSite;

/// Why a tab publication was rejected.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PublicationError {
    /// A title contains a control character.
    Title,
    /// The list is over the cap, repeats a tab, or claims a remainder it did not fill.
    List,
    /// The active tab is not in the list.
    Active,
}

/// One tab in a window publication.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TabSummary {
    id: TabId,
    title: String,
    site: Option<PublishedSite>,
}

impl TabSummary {
    /// A tab. `site` is absent on a new tab that has not opened a page.
    pub fn new(
        id: TabId,
        title: &str,
        site: Option<PublishedSite>,
    ) -> Result<Self, PublicationError> {
        if title.chars().any(char::is_control) {
            return Err(PublicationError::Title);
        }
        Ok(Self {
            id,
            title: title.to_string(),
            site,
        })
    }

    /// The tab id.
    pub fn id(&self) -> TabId {
        self.id
    }

    /// The title.
    pub fn title(&self) -> &str {
        &self.title
    }

    /// The site, with no query and no fragment, when the tab has opened a page.
    pub fn site(&self) -> Option<&PublishedSite> {
        self.site.as_ref()
    }
}

/// The browser tabs published with the window.
///
/// `omitted` is how many tabs did not fit. Zero means `tabs` is the whole list.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct WindowPublicationBrowserTabs {
    tabs: Vec<TabSummary>,
    omitted: usize,
    active: Option<TabId>,
}

impl WindowPublicationBrowserTabs {
    /// A publication of at most [`MAX_PUBLISHED_TABS`] tabs.
    ///
    /// A non-zero `omitted` requires the list to be full. `active` is either
    /// absent or one of `tabs`.
    pub fn try_new(
        tabs: Vec<TabSummary>,
        omitted: usize,
        active: Option<TabId>,
    ) -> Result<Self, PublicationError> {
        if tabs.len() > MAX_PUBLISHED_TABS || (omitted > 0 && tabs.len() != MAX_PUBLISHED_TABS) {
            return Err(PublicationError::List);
        }
        let mut seen = BTreeSet::new();
        for tab in &tabs {
            if !seen.insert(tab.id()) {
                return Err(PublicationError::List);
            }
        }
        if let Some(active) = active {
            if !seen.contains(&active) {
                return Err(PublicationError::Active);
            }
        }
        Ok(Self {
            tabs,
            omitted,
            active,
        })
    }

    /// The tabs that fit.
    pub fn tabs(&self) -> &[TabSummary] {
        &self.tabs
    }

    /// Tabs left out. Zero means [`Self::tabs`] is the whole list.
    pub fn omitted(&self) -> usize {
        self.omitted
    }

    /// The front tab, when there is one and it fit in the list.
    pub fn active(&self) -> Option<TabId> {
        self.active
    }
}
