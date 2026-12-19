//! Ownership references for people and groups inside an organization.
use crate::identifiers::{GroupId, OrganizationId, PrincipalId};

#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct OwnerCore<O, P, G> {
    organization: O,
    subject: OwnerRefCore<P, G>,
}

impl<O, P, G> OwnerCore<O, P, G> {
    pub fn new(organization: O, subject: OwnerRefCore<P, G>) -> Self {
        Self {
            organization,
            subject,
        }
    }

    pub fn person(organization: O, principal: P) -> Self {
        Self::new(organization, OwnerRefCore::Person(principal))
    }

    pub fn organization(&self) -> &O {
        &self.organization
    }

    pub fn subject(&self) -> &OwnerRefCore<P, G> {
        &self.subject
    }
}

pub type Owner = OwnerCore<OrganizationId, PrincipalId, GroupId>;

#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub enum OwnerRefCore<P, G> {
    Person(P),
    Group(G),
}

impl<P, G> OwnerRefCore<P, G> {
    pub fn kind(&self) -> &'static str {
        match self {
            Self::Person(_) => "person",
            Self::Group(_) => "group",
        }
    }
}

pub type OwnerRef = OwnerRefCore<PrincipalId, GroupId>;

impl OwnerRef {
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
    }
}
