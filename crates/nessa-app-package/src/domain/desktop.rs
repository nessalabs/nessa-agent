use std::collections::{BTreeSet, VecDeque};
use std::time::{Duration, Instant};

pub const MAX_NOTICES_UP: usize = 8;
pub const NOTICES_PER_WINDOW: usize = 10;
pub const TRAY_CHANGES_PER_WINDOW: usize = 20;
pub const RATE_WINDOW: Duration = Duration::from_secs(60);
pub const MAX_CALL_BYTES: usize = 4 * 1024;
pub const MAX_TAG_BYTES: usize = 64;
pub const MAX_LABEL_CHARS: usize = 40;
pub const MAX_TOOLTIP_CHARS: usize = 64;
pub const MAX_TRAY_ITEMS: usize = 8;

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum DesktopRequest {
    Notifications,
    Tray,
    LocalCode,
}

impl DesktopRequest {
    pub const ALL: [Self; 3] = [Self::LocalCode, Self::Notifications, Self::Tray];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Notifications => "notifications",
            Self::Tray => "tray",
            Self::LocalCode => "localCode",
        }
    }

    pub fn from_declaration(value: &str) -> Option<Self> {
        match value {
            "notifications" => Some(Self::Notifications),
            "tray" => Some(Self::Tray),
            _ => None,
        }
    }

    pub fn from_name(value: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|request| request.as_str() == value)
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DesktopGrants {
    digest: String,
    granted: BTreeSet<DesktopRequest>,
}

impl DesktopGrants {
    pub fn new(digest: impl Into<String>, granted: BTreeSet<DesktopRequest>) -> Self {
        Self {
            digest: digest.into(),
            granted,
        }
    }

    pub fn digest(&self) -> &str {
        &self.digest
    }

    pub fn granted(&self) -> &BTreeSet<DesktopRequest> {
        &self.granted
    }
}

#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct Tag(String);

impl Tag {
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

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NoticeRequest {
    tag: Tag,
    title: String,
    body: String,
}

impl NoticeRequest {
    pub fn new(tag: Tag, title: &str, body: &str) -> Result<Self, CallRefusal> {
        if title.chars().all(|c| c.is_whitespace() || c.is_control()) {
            return Err(CallRefusal::Malformed);
        }
        Ok(Self {
            tag,
            title: title.to_owned(),
            body: body.to_owned(),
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

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TrayMenu {
    tooltip: String,
    items: Vec<TrayItem>,
}

impl TrayMenu {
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

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum DesktopCall {
    Notify(NoticeRequest),
    Withdraw(Tag),
    SetTray(TrayMenu),
    ClearTray,
    Granted,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CallRefusal {
    TooLarge,
    Malformed,
    BadTag,
    BadItems,
}

impl CallRefusal {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::TooLarge => "too_large",
            Self::Malformed => "malformed",
            Self::BadTag => "bad_tag",
            Self::BadItems => "bad_items",
        }
    }
}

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
