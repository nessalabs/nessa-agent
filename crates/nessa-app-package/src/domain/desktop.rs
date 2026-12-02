//! What an installed app may do on this computer beyond its own window: post
//! notifications, keep one tray item, and run its own program. A manifest
//! asks; Cedar decides from this computer's grants (`DesktopGrants`,
//! `AppDesktopPolicyEvaluator`), and the app's host holds every call to the
//! limits here.

use std::collections::{BTreeSet, VecDeque};
use std::time::{Duration, Instant};

/// The most notices one app may have up at once.
pub const MAX_NOTICES_UP: usize = 8;
/// The most notices one app may post in [`RATE_WINDOW`].
pub const NOTICES_PER_WINDOW: usize = 10;
/// The most tray changes one app may make in [`RATE_WINDOW`].
pub const TRAY_CHANGES_PER_WINDOW: usize = 20;
/// The window the rates above count over.
pub const RATE_WINDOW: Duration = Duration::from_secs(60);
/// The longest call a page may make, as the bytes of its JSON.
pub const MAX_CALL_BYTES: usize = 4 * 1024;
/// The longest notice tag or tray item id, in bytes.
pub const MAX_TAG_BYTES: usize = 64;
/// A notice's title and body, and a tray item's label and tooltip, are cut
/// to these many characters.
pub const MAX_TITLE_CHARS: usize = 120;
pub const MAX_BODY_CHARS: usize = 240;
pub const MAX_LABEL_CHARS: usize = 40;
pub const MAX_TOOLTIP_CHARS: usize = 64;
/// The most menu items one tray item holds.
pub const MAX_TRAY_ITEMS: usize = 8;

/// Something an app may ask for on this computer. Asking grants nothing.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum DesktopRequest {
    /// Post notifications, under the app's own name.
    Notifications,
    /// Keep one item in the menu bar or notification area.
    Tray,
    /// Run its own program (a dynamic app's `server`) while it is open. Not
    /// declared in `desktop`: a manifest asks for it by naming a server.
    LocalCode,
}

impl DesktopRequest {
    /// Every one, in the order Settings names them.
    pub const ALL: [Self; 3] = [Self::LocalCode, Self::Notifications, Self::Tray];

    /// The request as a grants file and Cedar name it.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Notifications => "notifications",
            Self::Tray => "tray",
            Self::LocalCode => "localCode",
        }
    }

    /// The request a manifest's `desktop` word names, if any. Local code is
    /// never declared there.
    pub fn from_declaration(value: &str) -> Option<Self> {
        match value {
            "notifications" => Some(Self::Notifications),
            "tray" => Some(Self::Tray),
            _ => None,
        }
    }

    /// The request a grants file's word names, if any.
    pub fn from_name(value: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|request| request.as_str() == value)
    }
}

/// What this computer granted one package of an app: facts for Cedar
/// (`AppDesktopPolicyEvaluator`), kept in the launcher's grants file.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DesktopGrants {
    digest: String,
    granted: BTreeSet<DesktopRequest>,
}

impl DesktopGrants {
    /// `granted`, for the package whose digest is `digest`.
    pub fn new(digest: impl Into<String>, granted: BTreeSet<DesktopRequest>) -> Self {
        Self {
            digest: digest.into(),
            granted,
        }
    }

    /// The digest of the package these were made for.
    pub fn digest(&self) -> &str {
        &self.digest
    }

    /// Granted, for that package.
    pub fn granted(&self) -> &BTreeSet<DesktopRequest> {
        &self.granted
    }
}

/// A notice tag or tray item id: not empty, at most [`MAX_TAG_BYTES`], no
/// control characters.
#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct Tag(String);

impl Tag {
    /// `tag`, if it is one.
    ///
    /// # Errors
    /// [`CallRefusal::BadTag`] when it is empty, too long or holds a control
    /// character.
    pub fn new(tag: impl Into<String>) -> Result<Self, CallRefusal> {
        let tag = tag.into();
        if tag.is_empty() || tag.len() > MAX_TAG_BYTES || tag.chars().any(char::is_control) {
            return Err(CallRefusal::BadTag);
        }
        Ok(Self(tag))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// A notice the page asks to post, its text cut to what is shown.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NoticeRequest {
    tag: Tag,
    title: String,
    body: String,
}

impl NoticeRequest {
    /// The notice `tag`, its title and body cut to [`MAX_TITLE_CHARS`] and
    /// [`MAX_BODY_CHARS`].
    ///
    /// # Errors
    /// [`CallRefusal::Malformed`] when the title is blank.
    pub fn new(tag: Tag, title: &str, body: &str) -> Result<Self, CallRefusal> {
        let title = clip(title, MAX_TITLE_CHARS);
        if title.is_empty() {
            return Err(CallRefusal::Malformed);
        }
        Ok(Self {
            tag,
            title,
            body: clip(body, MAX_BODY_CHARS),
        })
    }

    pub fn tag(&self) -> &Tag {
        &self.tag
    }

    pub fn title(&self) -> &str {
        &self.title
    }

    pub fn body(&self) -> &str {
        &self.body
    }
}

/// One menu item of an app's tray item.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TrayItem {
    id: Tag,
    label: String,
}

impl TrayItem {
    pub fn id(&self) -> &str {
        self.id.as_str()
    }

    pub fn label(&self) -> &str {
        &self.label
    }
}

/// The tray item the page asks to show: at most [`MAX_TRAY_ITEMS`] items,
/// each with its own id and a label.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TrayMenu {
    tooltip: String,
    items: Vec<TrayItem>,
}

impl TrayMenu {
    /// `items` as `(id, label)`, the tooltip and labels cut to
    /// [`MAX_TOOLTIP_CHARS`] and [`MAX_LABEL_CHARS`].
    ///
    /// # Errors
    /// [`CallRefusal::BadTag`] for a bad id; [`CallRefusal::BadItems`] for
    /// too many items, a blank label or two with one id.
    pub fn new(
        tooltip: &str,
        items: impl IntoIterator<Item = (String, String)>,
    ) -> Result<Self, CallRefusal> {
        let mut ids = BTreeSet::new();
        let mut checked = Vec::new();
        for (id, label) in items {
            if checked.len() == MAX_TRAY_ITEMS {
                return Err(CallRefusal::BadItems);
            }
            let id = Tag::new(id)?;
            let label = clip(&label, MAX_LABEL_CHARS);
            if label.is_empty() || !ids.insert(id.clone()) {
                return Err(CallRefusal::BadItems);
            }
            checked.push(TrayItem { id, label });
        }
        Ok(Self {
            tooltip: clip(tooltip, MAX_TOOLTIP_CHARS),
            items: checked,
        })
    }

    pub fn tooltip(&self) -> &str {
        &self.tooltip
    }

    pub fn items(&self) -> &[TrayItem] {
        &self.items
    }
}

/// What an app's page asks its host to do. Each payload was checked as it
/// was made and cannot be changed after.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum DesktopCall {
    /// Post the notice, or replace the one up with its tag.
    Notify(NoticeRequest),
    /// Take the notice with this tag back.
    Withdraw(Tag),
    /// Show the tray item, or replace the one up.
    SetTray(TrayMenu),
    /// Remove the tray item.
    ClearTray,
    /// Which requests this computer grants now.
    Granted,
}

/// Why a call was refused before it reached anything.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CallRefusal {
    TooLarge,
    Malformed,
    /// A tag or item id that is empty, too long or holds a control character.
    BadTag,
    /// More menu items than a tray item holds, or two with one id.
    BadItems,
}

impl CallRefusal {
    /// The refusal's name, as the page is answered.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::TooLarge => "too_large",
            Self::Malformed => "malformed",
            Self::BadTag => "bad_tag",
            Self::BadItems => "bad_items",
        }
    }
}

/// `text` trimmed, and cut on a character to at most `max` and an ellipsis.
/// Control characters become spaces: a notice is one line of the app's.
pub fn clip(text: &str, max: usize) -> String {
    let text: String = text
        .trim()
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    match text.char_indices().nth(max) {
        None => text,
        Some((end, _)) => {
            let mut cut = text[..end].trim_end().to_owned();
            cut.push('…');
            cut
        }
    }
}

/// At most `limit` events in any `window`: what an app may post or change.
#[derive(Debug)]
pub struct RateWindow {
    limit: usize,
    window: Duration,
    times: VecDeque<Instant>,
}

impl RateWindow {
    pub fn new(limit: usize, window: Duration) -> Self {
        Self {
            limit,
            window,
            times: VecDeque::with_capacity(limit),
        }
    }

    /// Whether one more event fits at `now`; counted when it does.
    pub fn admit(&mut self, now: Instant) -> bool {
        while self
            .times
            .front()
            .is_some_and(|at| now.saturating_duration_since(*at) >= self.window)
        {
            self.times.pop_front();
        }
        if self.times.len() >= self.limit {
            return false;
        }
        self.times.push_back(now);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_rate_window_admits_its_limit_then_refuses_until_it_moves() {
        let start = Instant::now();
        let mut rate = RateWindow::new(2, Duration::from_secs(60));
        assert!(rate.admit(start));
        assert!(rate.admit(start + Duration::from_secs(1)));
        assert!(!rate.admit(start + Duration::from_secs(59)));
        assert!(rate.admit(start + Duration::from_secs(60)));
        assert!(!rate.admit(start + Duration::from_secs(60)));
    }
}
