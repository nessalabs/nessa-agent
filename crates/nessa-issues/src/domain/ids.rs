use nessa_auth::domain::{OrganizationId, PrincipalId};
use std::fmt;

use super::ValueError;

fn opaque(value: &str) -> Result<String, ValueError> {
    if value.is_empty() {
        return Err(ValueError::Empty);
    }
    if value.len() > 256 {
        return Err(ValueError::TooLong);
    }
    if value.trim() != value || value.chars().any(char::is_control) {
        return Err(ValueError::Malformed);
    }
    Ok(value.to_owned())
}

macro_rules! opaque_id {
    ($name:ident, $doc:literal) => {
        #[doc = $doc]
        #[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
        pub struct $name(String);

        impl $name {
            pub fn new(value: &str) -> Result<Self, ValueError> {
                opaque(value).map(Self)
            }

            pub fn as_str(&self) -> &str {
                &self.0
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(&self.0)
            }
        }
    };
}

opaque_id!(
    IssueId,
    "An issue's identity, minted when it was opened and never reused."
);
opaque_id!(EntryId, "One timeline entry's identity.");
opaque_id!(
    ProjectId,
    "The project (channel) an issue is in. The built-in Conversations channel is `default`."
);
opaque_id!(
    ThreadId,
    "A conversation that works on an issue, by its conversation id."
);

impl IssueId {
    pub fn mint() -> Self {
        Self(format!("iss_{}", uuid::Uuid::new_v4().simple()))
    }
}

impl EntryId {
    pub fn mint() -> Self {
        Self(format!("ent_{}", uuid::Uuid::new_v4().simple()))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct IssueNumber(u32);

impl IssueNumber {
    pub fn new(value: u32) -> Result<Self, ValueError> {
        if value == 0 {
            return Err(ValueError::Malformed);
        }
        Ok(Self(value))
    }

    pub fn get(self) -> u32 {
        self.0
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Owner {
    organization: OrganizationId,
    principal: PrincipalId,
}

impl Owner {
    pub fn new(organization: OrganizationId, principal: PrincipalId) -> Self {
        Self {
            organization,
            principal,
        }
    }

    pub fn organization(&self) -> &OrganizationId {
        &self.organization
    }

    pub fn principal(&self) -> &PrincipalId {
        &self.principal
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Actor {
    Person(PrincipalId),
    Thread(ThreadId),
    Tracker(super::ExternalSource),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_refuse_empty_long_and_padded_values() {
        assert!(ProjectId::new("ch_abc").is_ok());
        assert_eq!(ProjectId::new(""), Err(ValueError::Empty));
        assert_eq!(ProjectId::new(" a"), Err(ValueError::Malformed));
        assert_eq!(ThreadId::new(&"a".repeat(257)), Err(ValueError::TooLong));
        assert_eq!(IssueNumber::new(0), Err(ValueError::Malformed));
        assert_ne!(IssueId::mint(), IssueId::mint());
    }
}
