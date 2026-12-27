use std::future::Future;
use std::path::PathBuf;
use std::pin::Pin;

use serde::Serialize;

pub const LARGEST_SAVED_BYTES: u64 = 64 * 1024 * 1024;

pub const LARGEST_PART_BYTES: usize = 1024 * 1024;

const LONGEST_NAME_BYTES: usize = 255;

const FALLBACK_NAME: &str = "download";

pub fn suggested_name(asked: &str) -> String {
    let last = asked.rsplit(['/', '\\']).next().unwrap_or_default();
    let kept: String = last.chars().filter(|&c| !refused_in_name(c)).collect();
    let trimmed = kept.trim_matches(|c: char| c == '.' || c.is_whitespace());
    let mut name = String::with_capacity(trimmed.len().min(LONGEST_NAME_BYTES));
    for c in trimmed.chars() {
        if name.len() + c.len_utf8() > LONGEST_NAME_BYTES {
            break;
        }
        name.push(c);
    }
    let name = name.trim_end_matches(|c: char| c == '.' || c.is_whitespace());
    if name.is_empty() {
        FALLBACK_NAME.to_string()
    } else {
        name.to_string()
    }
}

fn refused_in_name(c: char) -> bool {
    c.is_control()
        || matches!(c, '<' | '>' | ':' | '"' | '|' | '?' | '*')
        || matches!(
            c,
            '\u{200E}' | '\u{200F}' | '\u{061C}' | '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}'
        )
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Chosen {
    Path(PathBuf),
    Cancelled,
    Unavailable(String),
}

pub trait SaveDestination: Send + Sync {
    fn choose(&self, name: String) -> Pin<Box<dyn Future<Output = Chosen> + Send>>;
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "state", rename_all = "kebab-case")]
pub enum Begun {
    Open { token: String },
    Cancelled,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum NotSavedReason {
    TooLarge,
    Malformed,
    NoDialog,
    NotOpen,
    NotWritten,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct FileNotSaved {
    pub reason: NotSavedReason,
    pub detail: String,
}

impl FileNotSaved {
    pub fn new(reason: NotSavedReason, detail: impl Into<String>) -> Self {
        Self {
            reason,
            detail: detail.into(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn suggests_one_plain_file_name() {
        for (asked, suggested) in [
            ("report.pdf", "report.pdf"),
            ("/etc/passwd", "passwd"),
            ("C:\\Users\\me\\notes.txt", "notes.txt"),
            ("..", "download"),
            ("", "download"),
            ("   .hidden  ", "hidden"),
            ("trail. . ", "trail"),
            ("a<b>c:d\"e|f?g*h.txt", "abcdefgh.txt"),
            ("line\nbreak\u{7}.txt", "linebreak.txt"),
            ("photo\u{202E}gnp.exe", "photognp.exe"),
            ("résumé.pdf", "résumé.pdf"),
        ] {
            assert_eq!(suggested_name(asked), suggested, "for {asked:?}");
        }
    }

    #[test]
    fn cuts_a_long_name_on_a_character_boundary() {
        let long = "é".repeat(200);
        let name = suggested_name(&long);
        assert!(name.len() <= LONGEST_NAME_BYTES);
        assert_eq!(name, "é".repeat(127));
    }

    #[test]
    fn says_its_outcomes_as_the_page_reads_them() {
        assert_eq!(
            serde_json::to_value(Begun::Open { token: "t".into() }).unwrap(),
            serde_json::json!({ "state": "open", "token": "t" })
        );
        assert_eq!(
            serde_json::to_value(Begun::Cancelled).unwrap(),
            serde_json::json!({ "state": "cancelled" })
        );
        assert_eq!(
            serde_json::to_value(FileNotSaved::new(NotSavedReason::NotOpen, "gone")).unwrap(),
            serde_json::json!({ "reason": "not-open", "detail": "gone" })
        );
    }
}
