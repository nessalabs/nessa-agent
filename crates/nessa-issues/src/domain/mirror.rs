//! A mirror: the Nessa issue that stands for one issue of an outside
//! tracker a project takes its issues from. GitHub owns its title, text and
//! whether it is open; Nessa owns the work on it. What the sync last saw of
//! the outside issue is kept per link, so it acts only on what the tracker
//! changed (`docs/state/services/gateway/issue-mirror-follow.md`).
use super::{Description, Title};
use sha2::{Digest, Sha256};

/// The outside issue's state when the sync last looked at it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Seen {
    Open,
    Closed,
    /// Deleted there: its own read and a read of its repository both said so.
    Gone,
}

impl Seen {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Open => "open",
            Self::Closed => "closed",
            Self::Gone => "gone",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "open" => Some(Self::Open),
            "closed" => Some(Self::Closed),
            "gone" => Some(Self::Gone),
            _ => None,
        }
    }
}

/// Whether a link is the one the sync keeps for a mirror, or a person's
/// pointer to an outside issue. Only the sync makes mirror links.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LinkRole {
    Mirror,
    Reference,
}

impl LinkRole {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Mirror => "mirror",
            Self::Reference => "reference",
        }
    }
}

/// What an outside issue's text becomes in Nessa: cleaned, cut to the
/// description limit with a link to the whole text, and the hash of the
/// text as the tracker gave it, so an unchanged text is never rewritten.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackerText {
    pub description: Description,
    /// The text's size as given, when it had to be cut.
    pub cut_from: Option<u64>,
    /// SHA-256 of the text as given, in hex.
    pub hash: String,
}

impl super::Issue {
    /// Take the tracker's title and text, each only where it differs. The
    /// description and the size of the text it was cut from go together,
    /// so one is never left from an earlier text.
    pub fn take_from_tracker(
        &self,
        base: u64,
        title: Option<super::Title>,
        text: Option<&TrackerText>,
        now: i64,
    ) -> Result<super::Change, super::IssueRefusal> {
        let mut change = self.edit(
            base,
            super::IssueEdit {
                title,
                description: text.map(|text| text.description.clone()),
                ..super::IssueEdit::default()
            },
            now,
        )?;
        if let Some(text) = text {
            change.issue.description_source_bytes = text.cut_from;
        }
        Ok(change)
    }
}

/// Line endings as `\n`; every other control character but a tab removed.
fn clean(raw: &str) -> String {
    raw.replace("\r\n", "\n")
        .replace('\r', "\n")
        .chars()
        .filter(|c| !c.is_control() || matches!(c, '\n' | '\t'))
        .collect()
}

/// `value` cut to at most `max` bytes on a character boundary.
fn cut(value: &str, max: usize) -> &str {
    if value.len() <= max {
        return value;
    }
    let mut end = max;
    while !value.is_char_boundary(end) {
        end -= 1;
    }
    &value[..end]
}

/// The hash a text is compared by.
pub fn text_hash(raw: &str) -> String {
    Sha256::digest(raw.as_bytes())
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// An outside title as an issue title: one line, within bounds. An empty
/// one is "Untitled".
pub fn tracker_title(raw: &str) -> Title {
    let line: String = clean(raw)
        .chars()
        .map(|c| if c.is_whitespace() { ' ' } else { c })
        .collect();
    Title::new(cut(line.trim(), Title::MAX_BYTES))
        .unwrap_or_else(|_| Title::new("Untitled").expect("a fixed title is valid"))
}

/// An outside text as a description. One over the limit keeps its start and
/// ends with a line saying where the whole of it is (`whole_at`).
pub fn tracker_text(raw: &str, whole_at: &str) -> TrackerText {
    let cleaned = clean(raw);
    let cleaned = cleaned.trim();
    let hash = text_hash(raw);
    if cleaned.len() <= Description::MAX_BYTES {
        return TrackerText {
            description: Description::new(cleaned).unwrap_or_default(),
            cut_from: None,
            hash,
        };
    }
    let mark = format!("\n\n… cut here. The whole text is on GitHub: {whole_at}");
    let keep = cut(cleaned, Description::MAX_BYTES.saturating_sub(mark.len()));
    TrackerText {
        description: Description::new(&format!("{}{mark}", keep.trim_end()))
            .or_else(|_| Description::new(cut(cleaned, Description::MAX_BYTES)))
            .unwrap_or_default(),
        cut_from: Some(u64::try_from(raw.len()).unwrap_or(u64::MAX)),
        hash,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_crlf_text_is_cleaned_cut_and_points_at_the_whole() {
        let raw = format!("Steps\r\n1. open\r2. \u{7}close\t{}", "x".repeat(40 * 1024));
        let text = tracker_text(&raw, "https://github.com/a/b/issues/1");
        let description = text.description.as_str();
        assert!(description.len() <= Description::MAX_BYTES);
        assert!(description.starts_with("Steps\n1. open\n2. close\t"));
        assert!(description.ends_with("on GitHub: https://github.com/a/b/issues/1"));
        assert!(!description.contains('\r') && !description.contains('\u{7}'));
        assert_eq!(text.cut_from, Some(raw.len() as u64));
        assert_eq!(text.hash, text_hash(&raw));
        assert_ne!(text.hash, text_hash("Steps"));
    }

    #[test]
    fn a_short_text_is_kept_whole_and_a_multibyte_cut_stays_on_a_boundary() {
        let short = tracker_text(" Safari only \r\n", "u");
        assert_eq!(short.description.as_str(), "Safari only");
        assert_eq!(short.cut_from, None);
        let wide = tracker_text(&"é".repeat(20 * 1024), "u");
        assert!(wide.description.as_str().len() <= Description::MAX_BYTES);
        assert!(wide.cut_from.is_some());
    }

    #[test]
    fn a_title_is_one_line_and_never_empty() {
        assert_eq!(
            tracker_title("Fix\r\nexport\t now").as_str(),
            "Fix export  now"
        );
        assert_eq!(tracker_title(" \u{0} ").as_str(), "Untitled");
        assert!(tracker_title(&"t".repeat(1000)).as_str().len() <= Title::MAX_BYTES);
    }
}
