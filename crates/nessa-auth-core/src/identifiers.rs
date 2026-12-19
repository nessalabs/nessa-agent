use crate::error::DomainError;

pub const MAX_IDENTIFIER_BYTES: usize = 256;

fn validate(value: String, field: &'static str) -> Result<Box<str>, DomainError> {
    if value.is_empty() {
        return Err(DomainError::InvalidValue {
            field,
            reason: "must not be empty",
        });
    }
    if value.trim() != value {
        return Err(DomainError::InvalidValue {
            field,
            reason: "must not have surrounding whitespace",
        });
    }
    if value.chars().any(char::is_control) {
        return Err(DomainError::InvalidValue {
            field,
            reason: "must not contain control characters",
        });
    }
    if value.len() > MAX_IDENTIFIER_BYTES {
        return Err(DomainError::InvalidValue {
            field,
            reason: "is too long",
        });
    }
    Ok(value.into_boxed_str())
}

macro_rules! string_value {
    ($name:ident, $field:literal) => {
        #[doc = concat!("Validated opaque ", $field, ". Equality compares the original text exactly.")]
        #[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
        pub struct $name(Box<str>);

        impl $name {
            pub fn new(value: impl Into<String>) -> Result<Self, DomainError> {
                validate(value.into(), $field).map(Self)
            }

            pub fn as_str(&self) -> &str {
                &self.0
            }
        }
    };
}

string_value!(PrincipalId, "principal id");
string_value!(OrganizationId, "organization id");
string_value!(MembershipId, "membership id");
string_value!(CredentialId, "credential id");
string_value!(AudienceId, "audience id");
string_value!(Action, "action");
string_value!(ResourceId, "resource id");
string_value!(GroupId, "group id");

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_ambiguous_identifier_text() {
        assert!(PrincipalId::new("").is_err());
        assert!(OrganizationId::new(" org-1").is_err());
        assert!(Action::new("read\nwrite").is_err());
    }

    #[test]
    fn preserves_valid_values_exactly() {
        let resource = ResourceId::new("projects/project-1").unwrap();
        assert_eq!(resource.as_str(), "projects/project-1");
    }

    fn retained_bytes(value: Box<str>) -> usize {
        String::from(value).capacity()
    }

    #[test]
    fn retains_only_the_validated_text_not_the_buffer_it_arrived_in() {
        let mut oversized = String::with_capacity(64 * 1024);
        oversized.push_str("principal-1");
        assert!(oversized.capacity() >= 64 * 1024);
        let identifier = PrincipalId::new(oversized).unwrap();
        assert_eq!(identifier.as_str(), "principal-1");
        assert_eq!(retained_bytes(identifier.0), "principal-1".len());
    }

    #[test]
    fn bounds_are_utf8_bytes_rather_than_characters() {
        let exact = "é".repeat(MAX_IDENTIFIER_BYTES / 2);
        assert_eq!(exact.len(), MAX_IDENTIFIER_BYTES);
        let identifier = CredentialId::new(exact.clone()).unwrap();
        assert_eq!(identifier.as_str().len(), MAX_IDENTIFIER_BYTES);
        assert!(CredentialId::new(exact + "é").is_err());
        assert!(CredentialId::new("a".repeat(MAX_IDENTIFIER_BYTES)).is_ok());
        assert!(CredentialId::new("a".repeat(MAX_IDENTIFIER_BYTES + 1)).is_err());
    }
}
