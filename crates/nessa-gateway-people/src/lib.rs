#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

mod attest;
mod chat_grants;
mod credentials;
mod enterprise;
mod folders;
mod groups;
mod guest_session;
mod linking;
mod org_policy;
mod owners;
mod pairing;
mod people;
mod sharing;
mod statement_code;
mod team;
mod transfer;
mod vouching;

pub use attest::{AttestArea, OrgAttest, OrgSeal, SignerSeal};
pub use chat_grants::{
    ChatGrant, ChatGrants, ChatGrantsArea, ChatRevoke, Grants, GrantsFollow, WebhookGrants,
};
pub use credentials::{
    BrowserLoginCodes, CredentialsArea, KeptForCredential, MintedCode, NotMinted, StillKept,
    Withdrawn,
};
pub use enterprise::{EnterpriseArea, WaitingInvite};
pub use folders::{FolderAsk, FolderGrants, FoldersArea, LinkedFolders};
pub use groups::{GroupsArea, WhoReaches};
pub use guest_session::{GuestSessionArea, GuestSessions, VisitorSessions};
pub use linking::{
    GatewayProver, GuestVisits, LinkAndShares, LinkDecision, LinkingArea, NotLinked, OrgLinkKeeper,
    ThisGateway, VisitRefusal,
};
pub use org_policy::{OrgPolicyArea, RuleFollower};
pub use owners::OwnersArea;
pub use people::{PeopleArea, Roster};
pub use sharing::{Eligible, EnterpriseOffers, NotShared, SharedChats, SharingArea, WorkShares};
pub use team::{
    ConnectorSignIns, OrganizationApp, RegisteredApp, TeamArea, TeamGithub, TeamRegistry,
};
pub use transfer::{OwnerTransfers, TransferArea};
pub use vouching::{Voucher, VouchingArea};
