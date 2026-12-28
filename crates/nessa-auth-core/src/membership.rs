#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub enum PrincipalKind {
    Human,
    Agent,
    Integration,
    Gateway,
}

impl PrincipalKind {
    pub const ALL: [Self; 4] = [Self::Human, Self::Agent, Self::Integration, Self::Gateway];
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub enum MembershipRole {
    Admin,
    Member,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub enum MembershipStatus {
    Active,
    Disabled,
}

impl MembershipStatus {
    pub fn is_active(self) -> bool {
        self == Self::Active
    }
}
