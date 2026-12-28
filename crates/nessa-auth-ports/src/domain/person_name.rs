use super::DomainError;

pub const MAX_PERSON_NAME_CHARS: usize = 64;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PersonName(Box<str>);

impl PersonName {
    pub fn new(value: impl Into<String>) -> Result<Self, DomainError> {
        let value = value.into();
        let invalid = |reason| {
            Err(DomainError::InvalidValue {
                field: "person name",
                reason,
            })
        };
        if value.is_empty() || value.chars().count() > MAX_PERSON_NAME_CHARS {
            return invalid("must be 1 to 64 characters");
        }
        if value.trim() != value || value.chars().any(char::is_control) {
            return invalid("must not have surrounding whitespace or control characters");
        }
        Ok(Self(value.into_boxed_str()))
    }

    pub fn unnamed() -> Self {
        Self("Unnamed person".into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_is_one_to_sixty_four_plain_characters() {
        assert!(PersonName::new("Ada Lovelace").is_ok());
        assert!(PersonName::new("é".repeat(64)).is_ok());
        for bad in ["", " Ada", "Ada ", "A\nda", &"x".repeat(65)] {
            assert!(PersonName::new(bad).is_err(), "{bad:?}");
        }
        let unnamed = PersonName::unnamed();
        assert_eq!(PersonName::new(unnamed.as_str()), Ok(unnamed));
    }
}
