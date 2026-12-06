use super::DomainError;

pub const MAX_EMAIL_BYTES: usize = 254;

#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct NormalizedEmail(Box<str>);

impl NormalizedEmail {
    pub fn parse(value: &str) -> Result<Self, DomainError> {
        let invalid = |reason| {
            Err(DomainError::InvalidValue {
                field: "email",
                reason,
            })
        };
        let trimmed = value.trim();
        if trimmed.len() > MAX_EMAIL_BYTES {
            return invalid("must be at most 254 bytes");
        }
        if trimmed
            .chars()
            .any(|each| each.is_whitespace() || each.is_control())
        {
            return invalid("must not hold whitespace or control characters");
        }
        let mut parts = trimmed.split('@');
        match (parts.next(), parts.next(), parts.next()) {
            (Some(local), Some(domain), None) if !local.is_empty() && !domain.is_empty() => {
                Ok(Self(trimmed.to_ascii_lowercase().into_boxed_str()))
            }
            _ => invalid("must be one local part and one domain around a single @"),
        }
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_email_is_trimmed_and_ascii_lower_cased_and_other_characters_stay_exact() {
        let parsed = NormalizedEmail::parse("  Ada.Lovelace@Example.COM \n").unwrap();
        assert_eq!(parsed.as_str(), "ada.lovelace@example.com");
        assert_eq!(parsed, NormalizedEmail::parse(parsed.as_str()).unwrap());
        assert_eq!(
            NormalizedEmail::parse("JÉRÔME@Example.com")
                .unwrap()
                .as_str(),
            "jÉrÔme@example.com"
        );
        assert_ne!(
            NormalizedEmail::parse("jérôme@example.com").unwrap(),
            NormalizedEmail::parse("JÉRÔME@example.com").unwrap()
        );
    }

    #[test]
    fn an_email_has_one_at_sign_two_parts_and_a_bounded_length() {
        let long = format!("{}@example.com", "a".repeat(MAX_EMAIL_BYTES));
        for bad in [
            "",
            "ada",
            "@example.com",
            "ada@",
            "ada@@example.com",
            "ada@example@com",
            "ada lovelace@example.com",
            "ada@exa\tmple.com",
            long.as_str(),
        ] {
            assert!(NormalizedEmail::parse(bad).is_err(), "{bad:?}");
        }
        let longest = format!("{}@example.com", "a".repeat(MAX_EMAIL_BYTES - 12));
        assert!(NormalizedEmail::parse(&longest).is_ok());
    }
}
