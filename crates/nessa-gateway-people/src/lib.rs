#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

mod enterprise;
mod groups;
mod org_policy;
mod owners;
mod people;

pub use enterprise::EnterpriseArea;
pub use groups::{GroupsArea, WhoReaches};
pub use org_policy::{OrgPolicyArea, RuleFollower};
pub use owners::OwnersArea;
pub use people::{PeopleArea, Roster};
