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
        core::iter::once(0)
            .chain(text.match_indices('.').map(|(dot, _)| dot + 1))
            .map(move |start| &text[start..])
            .filter(|domain| domain.contains('.'))
    }
}

fn check(text: &[u8]) -> Result<(), SourceError> {
    if text.len() > MAX_SOURCE_BYTES {
        return Err(SourceError::TooLong);
    }
    let mut labels = 0usize;
    for label in text.split(|byte| *byte == b'.') {
        check_label(label)?;
        labels += 1;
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
