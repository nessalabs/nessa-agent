//! Pure actor classification and organization membership role/status value types.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
/// Kind of actor. This classification conveys no permission or role itself;
/// which grants each kind may carry is decided by policy, which reads the kind
/// as a fact.
pub enum PrincipalKind {
    Human,
    Agent,
    Integration,
    /// Another person's (or another of the owner's) Nessa gateway, paired with
    /// this one. Only device pairing creates one; its id names the key it
    /// pinned at pairing.
    Gateway,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
/// Role within one organization. Policy and credential limits still apply to admins.
pub enum MembershipRole {
    Admin,
    Member,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
/// Whether this membership may currently participate in authentication.
pub enum MembershipStatus {
    Active,
    Disabled,
}

impl MembershipStatus {
    /// Whether this membership is active; this alone does not grant any action.
    pub fn is_active(self) -> bool {
        self == Self::Active
    }
}
