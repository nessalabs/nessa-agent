//! The enterprise's facts and the pure rules every authority store and every
//! organization runs over them. Nothing here reads a clock, a store or the
//! network: callers pass the time, the Cedar answer and where an organization
//! is held, and get back a decision or a set of facts.
//!
//! ```text
//!   change ──▶ decide(record) ──▶ record'            (authority, one write rule)
//!   record ──▶ view_for(org)  ──▶ view               (authority, what org sees)
//!   view   ──▶ apply_view     ──▶ held view          (organization, newest only)
//!   view   ──▶ visitor_facts / vouch_facts / share_path ──▶ facts for Cedar
//! ```
//!
//! The arrows are data flow. Contracts: `docs/design/enterprise-layer/contracts.md`.

mod change;
mod publication;
mod record;
mod values;
mod view;
mod visitor;

pub use change::{
    decide, found, Acceptance, Action, Actor, Change, ChangeFacts, Commit, Decision, JoiningPerson,
    OrgHolder, Permission, Refusal,
};
pub use publication::{
    accept_needs, OrgKeys, OrgPublication, PublicationParts, ShareSubject, MAX_NEEDS,
    MAX_PUBLISHED_PEOPLE, MAX_PUBLISHED_TEAMS,
};
pub use record::{
    Admins, EnterpriseOfOne, EnterpriseRecord, Founder, Invite, InviteState, InviteStatus, OrgRow,
    PersonRecord, Recovery, ServedEnterprise,
};
pub use values::{
    AdminSet, Binding, ClientId, Directory, EnterpriseId, EnterpriseName, IdentitySource, InviteId,
    Issuer, MembershipSource, OrgName, OrgPolicy, OrgState, PersonId, Revision, Sharing, Standing,
    Subject, VerifiedEmail, MAX_ENTERPRISE_ADMINS, MAX_REVISION,
};
pub use view::{
    apply_view, fresh, not_modified, view_for, Dropped, EnterpriseView, HeldMark, Membership,
    OrgEntry, PinnedKeys, TeamEntry, TeamMembers, ViewApplied, ViewOffer, DEFAULT_MAX_AGE_MS,
};
pub use visitor::{
    share_path, visitor_facts, vouch_facts, HeldStatements, VisitorClaim, VisitorFacts, VouchFacts,
};
