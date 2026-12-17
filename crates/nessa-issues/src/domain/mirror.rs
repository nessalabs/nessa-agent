use super::{Description, Labels, Status, Title};
use sha2::{Digest, Sha256};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Seen {
    Open,
    Closed,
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

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackerText {
    pub description: Description,
    pub cut_from: Option<u64>,
    pub hash: String,
}

impl super::Issue {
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

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProviderFields {
    pub title: Title,
    pub text: TrackerText,
    pub status: Status,
    pub labels: Labels,
}

impl ProviderFields {
    pub fn from_item(
        title: &str,
        body: &str,
        url: Option<&str>,
        state: &str,
        labels: &[String],
    ) -> Option<Self> {
        let labels = labels
            .iter()
            .filter_map(|label| super::Label::new(label).ok())
            .take(Labels::MAX)
            .collect();
        Some(Self {
            title: tracker_title(title),
            text: provider_text(body, url),
            status: Status::parse(state)?,
            labels: Labels::new(labels).ok()?,
        })
    }

    pub fn withdrawn() -> Self {
        Self {
            title: tracker_title(WITHDRAWN_TITLE),
            text: provider_text("", None),
            status: Status::Canceled,
            labels: Labels::default(),
        }
    }
}

pub const WITHDRAWN_TITLE: &str = "No longer shared by its provider";

impl super::Issue {
    pub fn take_from_provider(
        &self,
        base: u64,
        fields: ProviderFields,
        seen: Option<super::Status>,
        now: i64,
    ) -> Result<super::Change, super::IssueRefusal> {
        let edited = self.edit(
            base,
            super::IssueEdit {
                title: Some(fields.title),
                description: Some(fields.text.description.clone()),
                labels: Some(fields.labels),
                ..super::IssueEdit::default()
            },
            now,
        );
        let mut change = match edited {
            Ok(mut change) => {
                change.issue.description_source_bytes = fields.text.cut_from;
                Some(change)
            }
            Err(super::IssueRefusal::Unchanged) => None,
            Err(refused) => return Err(refused),
        };
        if seen != Some(fields.status) {
            for to in provider_moves(
                change.as_ref().map_or(self, |change| &change.issue).status,
                fields.status,
            ) {
                let from = change.as_ref().map_or(self, |change| &change.issue);
                let Ok(moved) = from.person_move(from.version, to, now) else {
                    break;
                };
                change = Some(match change {
                    None => moved,
                    Some(first) => first.then(moved),
                });
            }
        }
        change.ok_or(super::IssueRefusal::Unchanged)
    }
}

fn provider_moves(local: super::Status, provider: super::Status) -> Vec<super::PersonMove> {
    use super::{PersonMove, Status};
    match (local.is_closed(), provider) {
        (false, Status::Done) => vec![PersonMove::Close],
        (false, Status::Canceled) => vec![PersonMove::Cancel],
        (true, Status::Done) if local == Status::Canceled => {
            vec![PersonMove::Reopen, PersonMove::Close]
        }
        (true, Status::Canceled) if local == Status::Done => {
            vec![PersonMove::Reopen, PersonMove::Cancel]
        }
        (true, Status::Backlog) => vec![PersonMove::Reopen, PersonMove::Park],
        (true, status) if !status.is_closed() => vec![PersonMove::Reopen],
        (false, Status::Backlog) if local == Status::Todo => vec![PersonMove::Park],
        (false, Status::Todo | Status::Working | Status::Review) if local == Status::Backlog => {
            vec![PersonMove::Unpark]
        }
        _ => Vec::new(),
    }
}

pub fn provider_opening_status(provider: super::Status) -> super::Status {
    match provider {
        super::Status::Working | super::Status::Review => super::Status::Todo,
        status => status,
    }
}

fn clean(raw: &str) -> String {
    raw.replace("\r\n", "\n")
        .replace('\r', "\n")
        .chars()
        .filter(|c| !c.is_control() || matches!(c, '\n' | '\t'))
        .collect()
}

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

pub fn text_hash(raw: &str) -> String {
    Sha256::digest(raw.as_bytes())
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

pub fn tracker_title(raw: &str) -> Title {
    let line: String = clean(raw)
        .chars()
        .map(|c| if c.is_whitespace() { ' ' } else { c })
        .collect();
    Title::new(cut(line.trim(), Title::MAX_BYTES))
        .unwrap_or_else(|_| Title::new("Untitled").expect("a fixed title is valid"))
}

pub fn tracker_text(raw: &str, whole_at: &str) -> TrackerText {
    cut_text(raw, &format!("on GitHub: {whole_at}"))
}

pub fn provider_text(raw: &str, whole_at: Option<&str>) -> TrackerText {
    cut_text(
        raw,
        &whole_at.map_or_else(
            || "with the provider.".to_owned(),
            |url| format!("at {url}"),
        ),
    )
}

fn cut_text(raw: &str, whole_at: &str) -> TrackerText {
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
    let mark = format!("\n\n… cut here. The whole text is {whole_at}");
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
