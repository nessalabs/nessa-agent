use std::fmt::Write as _;

pub const MAX_ID_BYTES: usize = 256;
pub const MAX_TITLE_CHARS: usize = 120;
pub const MAX_BODY_CHARS: usize = 240;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct NoticeId {
    target: String,
    identifier: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoticeRefusal {
    MalformedId,
}

impl NoticeId {
    pub fn new(namespace: &str, parts: &[&str], target: &str) -> Result<Self, NoticeRefusal> {
        for part in parts.iter().chain([&target]) {
            if part.is_empty() || part.len() > MAX_ID_BYTES || part.chars().any(char::is_control) {
                return Err(NoticeRefusal::MalformedId);
            }
        }
        let mut identifier = format!("{namespace}.");
        for part in parts {
            let _ = write!(identifier, "{}.", part.len());
            for byte in part.bytes() {
                let _ = write!(identifier, "{byte:02x}");
            }
            identifier.push('.');
        }
        identifier.pop();
        Ok(Self {
            target: target.to_owned(),
            identifier,
        })
    }

    pub fn target(&self) -> &str {
        &self.target
    }

    pub fn identifier(&self) -> &str {
        &self.identifier
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notice {
    id: NoticeId,
    title: String,
    body: String,
}

impl Notice {
    pub fn new(id: NoticeId, title: &str, body: &str) -> Self {
        Self {
            id,
            title: clip(title, MAX_TITLE_CHARS),
            body: clip(body, MAX_BODY_CHARS),
        }
    }

    pub fn id(&self) -> &NoticeId {
        &self.id
    }

    pub fn title(&self) -> &str {
        &self.title
    }

    pub fn body(&self) -> &str {
        &self.body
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoticeAccess {
    Unsupported,
    NotAsked,
    Allowed,
    Denied,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_same_parts_are_the_same_notice() {
        let one = NoticeId::new("nessa.review", &["c1", "e1", "p1"], "c1").unwrap();
        let again = NoticeId::new("nessa.review", &["c1", "e1", "p1"], "c1").unwrap();
        assert_eq!(one, again);
        assert_eq!(one.identifier(), again.identifier());
        assert_eq!(one.target(), "c1");
        assert_ne!(
            one.identifier(),
            NoticeId::new("nessa.app", &["c1", "e1", "p1"], "c1")
                .unwrap()
                .identifier()
        );
    }

    #[test]
    fn parts_cannot_run_into_each_other() {
        let left = NoticeId::new("n", &["ab", "c"], "t").unwrap();
        let right = NoticeId::new("n", &["a", "bc"], "t").unwrap();
        assert_ne!(left.identifier(), right.identifier());
    }

    #[test]
    fn the_identifier_holds_only_plain_characters() {
        let id = NoticeId::new("nessa.review", &["conv/ü", "exec \"x\"", "perm"], "c").unwrap();
        assert!(id
            .identifier()
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '.'));
    }

    #[test]
    fn malformed_parts_are_refused() {
        let made = |parts: &[&str], target: &str| NoticeId::new("n", parts, target);
        assert_eq!(made(&["", "e"], "t"), Err(NoticeRefusal::MalformedId));
        assert_eq!(made(&["c", "e\0"], "t"), Err(NoticeRefusal::MalformedId));
        assert_eq!(made(&["c"], ""), Err(NoticeRefusal::MalformedId));
        let long = "x".repeat(MAX_ID_BYTES + 1);
        assert_eq!(made(&["c", &long], "t"), Err(NoticeRefusal::MalformedId));
        assert!(made(&["c", &"x".repeat(MAX_ID_BYTES)], "t").is_ok());
    }

    #[test]
    fn long_text_is_cut_on_a_character() {
        let id = NoticeId::new("n", &["c"], "c").unwrap();
        let notice = Notice::new(id, &"é".repeat(500), "  a\nb  ");
        assert_eq!(notice.title().chars().count(), MAX_TITLE_CHARS + 1);
        assert!(notice.title().ends_with('…'));
        assert_eq!(notice.body(), "a b");
    }
}
