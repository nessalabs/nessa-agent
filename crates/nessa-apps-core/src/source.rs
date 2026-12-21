pub const MAX_SOURCE_BYTES: usize = 253;
const MAX_LABEL_BYTES: usize = 63;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SourceError {
    TooLong,
    OneLabel,
    EmptyLabel,
    LabelTooLong,
    HyphenAtLabelEdge,
    InvalidCharacter,
}

#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct AppSource(String);

impl AppSource {
    pub fn new(text: impl Into<String>) -> Result<Self, SourceError> {
        let text = text.into();
        check(text.as_bytes())?;
        Ok(Self(text))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn domains(&self) -> impl Iterator<Item = &str> {
        let text = self.0.as_str();
        domain_starts(text.as_bytes()).map(move |start| &text[start..])
    }
}

pub(crate) fn domain_starts(text: &[u8]) -> DomainStarts<'_> {
    DomainStarts {
        text,
        next: Some(0),
    }
}

pub(crate) struct DomainStarts<'a> {
    text: &'a [u8],
    next: Option<usize>,
}

impl Iterator for DomainStarts<'_> {
    type Item = usize;

    fn next(&mut self) -> Option<usize> {
        let start = self.next.take()?;
        let mut at = start;
        while at < self.text.len() {
            if self.text[at] == b'.' {
                self.next = Some(at + 1);
                return Some(start);
            }
            at += 1;
        }
        None
    }
}

pub(crate) fn check(text: &[u8]) -> Result<(), SourceError> {
    if text.len() > MAX_SOURCE_BYTES {
        return Err(SourceError::TooLong);
    }
    let mut labels = 0usize;
    let mut start = 0usize;
    let mut at = 0usize;
    while at <= text.len() {
        if at == text.len() || text[at] == b'.' {
            check_label(&text[start..at])?;
            labels += 1;
            start = at + 1;
        }
        at += 1;
    }
    if labels < 2 {
        return Err(SourceError::OneLabel);
    }
    Ok(())
}

fn check_label(label: &[u8]) -> Result<(), SourceError> {
    let (Some(first), Some(last)) = (label.first(), label.last()) else {
        return Err(SourceError::EmptyLabel);
    };
    if label.len() > MAX_LABEL_BYTES {
        return Err(SourceError::LabelTooLong);
    }
    if !label
        .iter()
        .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || *byte == b'-')
    {
        return Err(SourceError::InvalidCharacter);
    }
    if *first == b'-' || *last == b'-' {
        return Err(SourceError::HyphenAtLabelEdge);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{AppSource, SourceError, MAX_SOURCE_BYTES};

    #[test]
    fn spec_plugin_006_a_source_is_a_lowercase_domain_of_two_labels_or_more() {
        for (text, error) in [
            ("", SourceError::EmptyLabel),
            ("example", SourceError::OneLabel),
            ("Example.com", SourceError::InvalidCharacter),
            ("https://example.com", SourceError::InvalidCharacter),
            ("example.com/apps", SourceError::InvalidCharacter),
            ("example..com", SourceError::EmptyLabel),
            (".example.com", SourceError::EmptyLabel),
            ("example.com.", SourceError::EmptyLabel),
            ("-apps.example.com", SourceError::HyphenAtLabelEdge),
            ("apps-.example.com", SourceError::HyphenAtLabelEdge),
            ("exam ple.com", SourceError::InvalidCharacter),
        ] {
            assert_eq!(AppSource::new(text), Err(error), "{text:?}");
        }
        let label = "a".repeat(64);
        assert_eq!(
            AppSource::new(format!("{label}.com")),
            Err(SourceError::LabelTooLong)
        );
        let long = ["a"; 128].join(".");
        assert!(long.len() > MAX_SOURCE_BYTES);
        assert_eq!(AppSource::new(long), Err(SourceError::TooLong));
        assert_eq!(
            AppSource::new("apps-1.example.com").unwrap().as_str(),
            "apps-1.example.com"
        );
    }

    #[test]
    fn spec_plugin_006_a_source_lies_under_each_of_its_parent_domains() {
        let source = AppSource::new("eu.apps.example.com").unwrap();
        assert_eq!(
            source.domains().collect::<Vec<_>>(),
            ["eu.apps.example.com", "apps.example.com", "example.com"]
        );
        let source = AppSource::new("example.com").unwrap();
        assert_eq!(source.domains().collect::<Vec<_>>(), ["example.com"]);
    }
}
