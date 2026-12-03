use super::{GroupId, OrganizationId, PrincipalId};

#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct Owner {
    organization: OrganizationId,
    subject: OwnerRef,
}

impl Owner {
    pub fn new(organization: OrganizationId, subject: OwnerRef) -> Self {
        Self {
            organization,
            subject,
        }
    }

    pub fn person(organization: OrganizationId, principal: PrincipalId) -> Self {
        Self::new(organization, OwnerRef::Person(principal))
    }

    pub fn organization(&self) -> &OrganizationId {
        &self.organization
    }

    pub fn subject(&self) -> &OwnerRef {
        &self.subject
    }
}

#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum OwnerRef {
    Person(PrincipalId),
    Group(GroupId),
}

impl OwnerRef {
    pub fn kind(&self) -> &'static str {
        match self {
            Self::Person(_) => "person",
            Self::Group(_) => "group",
        }
    }

    pub fn id(&self) -> &str {
        match self {
            Self::Person(principal) => principal.as_str(),
            Self::Group(group) => group.as_str(),
        }
    }

    pub fn parse(kind: &str, id: &str) -> Option<Self> {
        match kind {
            "person" => PrincipalId::new(id).ok().map(Self::Person),
            "group" => GroupId::new(id).ok().map(Self::Group),
            _ => None,
        }
    }

    pub fn cedar_id(&self) -> String {
        format!("{}:{}", self.kind(), self.id())
    }

    pub fn as_person(&self) -> Option<&PrincipalId> {
        match self {
            Self::Person(principal) => Some(principal),
            Self::Group(_) => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_owner_ref_reads_back_from_its_kind_and_id() {
        for owner in [
            OwnerRef::Person(PrincipalId::new("p1").unwrap()),
            OwnerRef::Group(GroupId::new("g1").unwrap()),
        ] {
            assert_eq!(
                OwnerRef::parse(owner.kind(), owner.id()),
                Some(owner.clone())
            );
        }
        assert_eq!(OwnerRef::parse("team", "p1"), None);
        assert_eq!(
            OwnerRef::Group(GroupId::new("g1").unwrap()).cedar_id(),
            "group:g1"
        );
        assert_eq!(
            OwnerRef::Group(GroupId::new("g1").unwrap()).as_person(),
            None
        );
    }
}
