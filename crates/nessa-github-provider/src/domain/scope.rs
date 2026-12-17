//! A scope is one GitHub repository, named by its numeric id so a rename or
//! a transfer of the repository keeps it.

const PREFIX: &str = "repository-";

/// `repository-<numeric repository id>`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Scope(u64);

impl Scope {
    /// `None` for anything but `repository-` followed by a positive decimal
    /// id with no sign or leading zero.
    pub fn parse(text: &str) -> Option<Self> {
        let digits = text.strip_prefix(PREFIX)?;
        if digits.is_empty()
            || digits.starts_with('0')
            || !digits.bytes().all(|b| b.is_ascii_digit())
        {
            return None;
        }
        digits.parse().ok().map(Self)
    }

    pub fn from_repository(id: u64) -> Option<Self> {
        (id > 0).then_some(Self(id))
    }

    pub fn repository(self) -> u64 {
        self.0
    }
}

impl std::fmt::Display for Scope {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{PREFIX}{}", self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_positive_decimal_repository_id_is_a_scope() {
        let scope = Scope::parse("repository-42").unwrap();
        assert_eq!(
            (scope.repository(), scope.to_string()),
            (42, "repository-42".into())
        );
        for text in [
            "repository-",
            "repository-0",
            "repository-042",
            "repository-+4",
            "repository-4a",
            "repo-42",
            "repository-99999999999999999999999",
        ] {
            assert!(Scope::parse(text).is_none(), "{text}");
        }
        assert!(Scope::from_repository(0).is_none());
    }
}
