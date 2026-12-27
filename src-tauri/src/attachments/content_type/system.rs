use std::path::Path;
use std::sync::Arc;

#[cfg(not(any(target_os = "macos", target_os = "linux")))]
use super::elsewhere::SystemTypes;
#[cfg(target_os = "linux")]
use super::linux::SystemTypes;
#[cfg(target_os = "macos")]
use super::macos::SystemTypes;

pub trait ContentTypes: Send + Sync {
    fn of(&self, path: &Path) -> String;
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
pub(super) fn settled(answer: &str) -> String {
    let named = answer
        .split(';')
        .next()
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase();
    let (kind, subtype) = match named.split_once('/') {
        Some(split) => split,
        None => return String::new(),
    };
    if kind.is_empty()
        || subtype.is_empty()
        || subtype.contains('/')
        || named.contains(char::is_whitespace)
    {
        return String::new();
    }
    named
}

pub fn content_types() -> Arc<dyn ContentTypes> {
    Arc::new(SystemTypes)
}

#[cfg(all(test, any(target_os = "macos", target_os = "linux")))]
mod tests {
    use super::*;

    #[test]
    fn a_plain_type_is_carried_through() {
        assert_eq!(settled("image/png"), "image/png");
    }

    #[test]
    fn whitespace_and_parameters_are_cut_away() {
        assert_eq!(settled("image/svg+xml\n"), "image/svg+xml");
        assert_eq!(settled("text/plain; charset=utf-8"), "text/plain");
        assert_eq!(settled("  application/pdf  "), "application/pdf");
    }

    #[test]
    fn an_answer_is_lowercased() {
        assert_eq!(settled("IMAGE/JPEG"), "image/jpeg");
    }

    #[test]
    fn anything_that_is_not_a_type_is_no_answer() {
        for answer in [
            "",
            "\n",
            "unknown",
            "xdg-mime: command not found",
            "/png",
            "image/",
            "image/png is what it is",
            "image/png/and-more",
            ";charset=utf-8",
        ] {
            assert_eq!(settled(answer), "", "{answer:?}");
        }
    }

    #[test]
    fn a_type_the_panels_table_lacks_still_arrives_as_an_image() {
        for answer in ["image/vnd.microsoft.icon", "image/jp2", "image/x-xbitmap"] {
            assert!(settled(answer).starts_with("image/"), "{answer}");
        }
    }
}
