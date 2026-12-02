//! What an installed app may do on this computer beyond its own window: post
//! notifications and keep one tray item. A manifest asks; only this
//! computer's grants allow (`DesktopGrants`), and the app's host holds every
//! call to the limits here.

use std::collections::{BTreeSet, VecDeque};
use std::time::{Duration, Instant};

use serde::Deserialize;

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
}

impl DesktopRequest {
    /// Both, in the order a dialog names them.
    pub const ALL: [Self; 2] = [Self::Notifications, Self::Tray];

    /// The request as a manifest declares it.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Notifications => "notifications",
            Self::Tray => "tray",
        }
    }

    /// The request a manifest's word names, if any.
    pub fn from_declaration(value: &str) -> Option<Self> {
        match value {
            "notifications" => Some(Self::Notifications),
            "tray" => Some(Self::Tray),
            _ => None,
        }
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

#[derive(Deserialize)]
#[serde(tag = "call", rename_all = "camelCase", deny_unknown_fields)]
enum Wire {
    Notify {
        tag: String,
        title: String,
        #[serde(default)]
        body: String,
    },
    Withdraw {
        tag: String,
    },
    SetTray {
        #[serde(default)]
        tooltip: String,
        items: Vec<WireItem>,
    },
    ClearTray,
    Granted,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WireItem {
    id: String,
    label: String,
}

/// The call `bytes` holds, its text cut to what is shown.
///
/// # Errors
/// Refuses a call that is too large, malformed, or names a bad tag or items.
pub fn parse_call(bytes: &[u8]) -> Result<DesktopCall, CallRefusal> {
    if bytes.len() > MAX_CALL_BYTES {
        return Err(CallRefusal::TooLarge);
    }
    let wire: Wire = serde_json::from_slice(bytes).map_err(|_| CallRefusal::Malformed)?;
    Ok(match wire {
        Wire::Notify { tag, title, body } => {
            let title = clip(&title, MAX_TITLE_CHARS);
            if title.is_empty() {
                return Err(CallRefusal::Malformed);
            }
            DesktopCall::Notify {
                tag: checked_tag(tag)?,
                title,
                body: clip(&body, MAX_BODY_CHARS),
            }
        }
        Wire::Withdraw { tag } => DesktopCall::Withdraw {
            tag: checked_tag(tag)?,
        },
        Wire::SetTray { tooltip, items } => {
            if items.len() > MAX_TRAY_ITEMS {
                return Err(CallRefusal::BadItems);
            }
            let mut ids = BTreeSet::new();
            let mut checked = Vec::with_capacity(items.len());
            for item in items {
                let id = checked_tag(item.id)?;
                let label = clip(&item.label, MAX_LABEL_CHARS);
                if label.is_empty() || !ids.insert(id.clone()) {
                    return Err(CallRefusal::BadItems);
                }
                checked.push(TrayItem { id, label });
            }
            DesktopCall::SetTray {
                tooltip: clip(&tooltip, MAX_TOOLTIP_CHARS),
                items: checked,
            }
        }
        Wire::ClearTray => DesktopCall::ClearTray,
        Wire::Granted => DesktopCall::Granted,
    })
}

fn checked_tag(tag: String) -> Result<String, CallRefusal> {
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
    fn a_notice_call_is_cut_to_what_is_shown() {
        let call = format!(
            r#"{{"call":"notify","tag":"t","title":"{}","body":"a\nb"}}"#,
            "é".repeat(500)
        );
        let DesktopCall::Notify { title, body, .. } = parse_call(call.as_bytes()).unwrap() else {
            panic!("not a notice");
        };
        assert_eq!(title.chars().count(), MAX_TITLE_CHARS + 1);
        assert!(title.ends_with('…'));
        assert_eq!(body, "a b");
    }

    #[test]
    fn bad_calls_are_refused() {
        let refused = |text: &str| parse_call(text.as_bytes()).unwrap_err();
        assert_eq!(refused("{"), CallRefusal::Malformed);
        assert_eq!(refused(r#"{"call":"launch"}"#), CallRefusal::Malformed);
        assert_eq!(
            refused(r#"{"call":"notify","tag":"t","title":"x","extra":1}"#),
            CallRefusal::Malformed
        );
        assert_eq!(
            refused(r#"{"call":"notify","tag":"t","title":"  "}"#),
            CallRefusal::Malformed
        );
        assert_eq!(
            refused(r#"{"call":"notify","tag":"","title":"x"}"#),
            CallRefusal::BadTag
        );
        let long = "x".repeat(MAX_TAG_BYTES + 1);
        assert_eq!(
            refused(&format!(r#"{{"call":"withdraw","tag":"{long}"}}"#)),
            CallRefusal::BadTag
        );
        assert_eq!(
            refused(
                r#"{"call":"setTray","items":[{"id":"a","label":"A"},{"id":"a","label":"B"}]}"#
            ),
            CallRefusal::BadItems
        );
        let many: Vec<String> = (0..=MAX_TRAY_ITEMS)
            .map(|n| format!(r#"{{"id":"i{n}","label":"L"}}"#))
            .collect();
        assert_eq!(
            refused(&format!(
                r#"{{"call":"setTray","items":[{}]}}"#,
                many.join(",")
            )),
            CallRefusal::BadItems
        );
        assert_eq!(
            refused(&" ".repeat(MAX_CALL_BYTES + 1)),
            CallRefusal::TooLarge
        );
    }

    #[test]
    fn tray_and_plain_calls_parse() {
        assert_eq!(
            parse_call(br#"{"call":"setTray","tooltip":"T","items":[{"id":"a","label":"Open"}]}"#),
            Ok(DesktopCall::SetTray {
                tooltip: "T".into(),
                items: vec![TrayItem {
                    id: "a".into(),
                    label: "Open".into()
                }]
            })
        );
        assert_eq!(
            parse_call(br#"{"call":"clearTray"}"#),
            Ok(DesktopCall::ClearTray)
        );
        assert_eq!(
            parse_call(br#"{"call":"granted"}"#),
            Ok(DesktopCall::Granted)
        );
    }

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
