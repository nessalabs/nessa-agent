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

/// One menu item of an app's tray item.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TrayItem {
    pub id: String,
    pub label: String,
}

/// What an app's page asks its host to do.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum DesktopCall {
    /// Post the notice `tag`, or replace the one up with that tag.
    Notify {
        tag: String,
        title: String,
        body: String,
    },
    /// Take the notice `tag` back.
    Withdraw { tag: String },
    /// Show the tray item, or replace the one up.
    SetTray {
        tooltip: String,
        items: Vec<TrayItem>,
    },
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

/// `tag` as a notice tag or tray item id, if it is one.
pub(crate) fn checked_tag(tag: String) -> Result<String, CallRefusal> {
    if tag.is_empty() || tag.len() > MAX_TAG_BYTES || tag.chars().any(char::is_control) {
        return Err(CallRefusal::BadTag);
    }
    Ok(tag)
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
