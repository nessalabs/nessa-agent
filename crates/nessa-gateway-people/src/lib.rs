#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

mod attest;
mod credentials;
mod enterprise;
mod groups;
mod linking;
mod org_policy;
mod owners;
mod people;

pub use attest::{AttestArea, OrgAttest, OrgSeal, SignerSeal};
pub use credentials::{
    BrowserLoginCodes, CredentialsArea, MintedCode, NotMinted, StillKept, TunnelSecrets, Withdrawn,
};
pub use enterprise::EnterpriseArea;
pub use groups::{GroupsArea, WhoReaches};
pub use linking::{
    GatewayProver, GuestVisits, LinkAndShares, LinkDecision, LinkingArea, NotLinked, OrgLinkKeeper,
    ThisGateway, VisitRefusal,
};
pub use org_policy::{OrgPolicyArea, RuleFollower};
pub use owners::OwnersArea;
pub use people::{PeopleArea, Roster};
