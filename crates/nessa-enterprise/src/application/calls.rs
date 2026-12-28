use crate::application::{
    Authority, BindAnswer, EnterpriseFeed, EnterpriseIdSource, EnterprisePolicyEvaluator,
    EnterpriseSigner, EnterpriseStore, LeaveWake, SignedView, StoreAnswer, ViewAnswer,
};
use crate::domain::{
    Acceptance, Actor, AdminSet, AuthorityAddress, AuthorityTlsRoots, Binding, Change, Digest,
    EnterpriseId, HeldMark, IdentitySource, InviteId, InviteRef, InviteToken, Milliseconds,
    OrgName, OrgPolicy, OrgPublication, PersonId, Refusal, Revision, ShareSubject, VerifiedEmail,
};
use nessa_auth::{domain::DomainError, domain::OrganizationId, domain::PersonName};
use std::sync::Arc;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ErrorCode {
    Refused(Refusal),
    Conflict,
    UnknownEnterprise,
    Busy,
    Unavailable,
    Malformed,
    Unauthenticated,
    SessionInvalid,
}

impl ErrorCode {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Refused(refusal) => refusal.as_str(),
            Self::Conflict => "conflict",
            Self::UnknownEnterprise => "unknown_enterprise",
            Self::Busy => "busy",
            Self::Unavailable => "unavailable",
            Self::Malformed => "malformed",
            Self::Unauthenticated => "unauthenticated",
            Self::SessionInvalid => "session_invalid",
        }
    }

    pub fn all() -> Vec<Self> {
        Refusal::ALL
            .into_iter()
            .map(Self::Refused)
            .chain([
                Self::Conflict,
                Self::UnknownEnterprise,
                Self::Busy,
                Self::Unavailable,
                Self::Malformed,
                Self::Unauthenticated,
                Self::SessionInvalid,
            ])
            .collect()
    }

    pub fn parse(text: &str) -> Option<Self> {
        Self::all().into_iter().find(|code| code.as_str() == text)
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum AdminChange {
    Invite {
        organization_name: OrgName,
        expires_at_ms: Milliseconds,
    },
    WithdrawInvite {
        invite: InviteRef,
    },
    RemoveOrg {
        organization: OrganizationId,
    },
    SetPolicy {
        policy: OrgPolicy,
    },
    SetIdentity {
        identity: IdentitySource,
    },
    SetAdmins {
        admins: AdminSet,
    },
    Rename {
        person: PersonId,
        display_name: PersonName,
    },
    Suspend {
        person: PersonId,
    },
    Restore {
        person: PersonId,
    },
    Remove {
        person: PersonId,
    },
    RecoverAdmin {
        organization: OrganizationId,
        person: PersonId,
    },
}

pub const MAX_ADMIN_PEOPLE_PAGE: usize = 32;
pub const MAX_ADMIN_PEOPLE_QUERY_BYTES: usize = 256;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AdminPersonOrg {
    pub organization: OrganizationId,
    pub name: OrgName,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AdminPerson {
    pub person: PersonId,
    pub name: PersonName,
    pub email: Option<VerifiedEmail>,
    pub standing: crate::domain::Standing,
    pub organizations: Vec<AdminPersonOrg>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AdminPeoplePage {
    pub people: Vec<AdminPerson>,
    pub after: Option<PersonId>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Call {
    View {
        organization: OrganizationId,
        after: Option<HeldMark>,
    },
    Publish {
        publication: OrgPublication,
    },
    Join {
        acceptance: Acceptance,
    },
    Leave {
        organization: OrganizationId,
    },
    Bind {
        binding: Binding,
        email: Option<VerifiedEmail>,
        display_name: PersonName,
    },
    Offer {
        subject: ShareSubject,
        offer_revision: Revision,
    },
    WithdrawOffer {
        subject: ShareSubject,
        offer_revision: Revision,
    },
    Admin {
        session: String,
        expected: Revision,
        change: AdminChange,
    },
    AdminPeople {
        person: PersonId,
        query: Option<String>,
        after: Option<PersonId>,
        standing: Option<crate::domain::Standing>,
    },
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Answer {
    View(SignedView),
    NotModified,
    Committed(Revision),
    Invited {
        revision: Revision,
        invite: InviteRef,
        token: Box<InviteToken>,
    },
    Unchanged,
    Bound {
        person: PersonId,
        revision: Revision,
    },
    People(AdminPeoplePage),
    Error {
        code: ErrorCode,
        message: String,
    },
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Caller {
    Organization(OrganizationId),
    Admin {
        person: PersonId,
        via: OrganizationId,
        enterprise: EnterpriseId,
    },
}

#[derive(Clone, Copy)]
enum Target {
    Named,
    Held,
}

pub struct AuthorityCalls {
    authority: Authority,
    store: Arc<dyn EnterpriseStore>,
    feed: Arc<dyn EnterpriseFeed>,
    policy: Arc<dyn EnterprisePolicyEvaluator>,
    signer: Arc<dyn EnterpriseSigner>,
    address: AuthorityAddress,
    tls_roots: AuthorityTlsRoots,
    leave_wake: Option<LeaveWake>,
}

pub(crate) fn refused(refusal: Refusal) -> Answer {
    error(ErrorCode::Refused(refusal), refusal.as_str())
}

fn error(code: ErrorCode, message: &str) -> Answer {
    Answer::Error {
        code,
        message: message.to_owned(),
    }
}

fn unread() -> Answer {
    error(
        ErrorCode::Unavailable,
        "the authority's store could not be read",
    )
}

fn unwritten() -> Answer {
    error(
        ErrorCode::Unavailable,
        "the store could not write the change with its audit",
    )
}

fn written(answer: StoreAnswer, conflict: ErrorCode, target: Target) -> Answer {
    match answer {
        StoreAnswer::Committed(revision) => Answer::Committed(revision),
        StoreAnswer::Unchanged => Answer::Unchanged,
        StoreAnswer::Conflict => error(conflict, conflict.as_str()),
        StoreAnswer::Refused(refusal) => refused(refusal),
        StoreAnswer::UnknownEnterprise => match target {
            Target::Named => error(ErrorCode::UnknownEnterprise, "no such enterprise"),
            Target::Held => error(
                ErrorCode::Unavailable,
                "the enterprise holding the organization changed before the change committed",
            ),
        },
        StoreAnswer::Unavailable => unwritten(),
    }
}

fn not_for(caller: &Caller) -> Answer {
    let wanted = match caller {
        Caller::Organization(_) => "an admin change needs an admin caller",
        Caller::Admin { .. } => "an admin caller sends only admin changes",
    };
    error(ErrorCode::Malformed, wanted)
}

impl AuthorityCalls {
    pub fn new(
        store: Arc<dyn EnterpriseStore>,
        feed: Arc<dyn EnterpriseFeed>,
        policy: Arc<dyn EnterprisePolicyEvaluator>,
        ids: Arc<dyn EnterpriseIdSource>,
        signer: Arc<dyn EnterpriseSigner>,
        address: AuthorityAddress,
    ) -> Self {
        let tls_roots = AuthorityTlsRoots::single(*address.tls_root_sha256());
        Self {
            authority: Authority::new(store.clone(), policy.clone(), ids),
            store,
            feed,
            policy,
            signer,
            address,
            tls_roots,
            leave_wake: None,
        }
    }

    pub fn in_process(
        store: Arc<dyn EnterpriseStore>,
        feed: Arc<dyn EnterpriseFeed>,
        policy: Arc<dyn EnterprisePolicyEvaluator>,
        ids: Arc<dyn EnterpriseIdSource>,
        signer: Arc<dyn EnterpriseSigner>,
    ) -> Self {
        let origin = nessa_types::http_origin::HttpOrigin::parse("https://localhost")
            .expect("https://localhost is a valid origin");
        Self::new(
            store,
            feed,
            policy,
            ids,
            signer,
            AuthorityAddress::new(origin, [0u8; 32]),
        )
    }

    pub fn with_next_tls_root(mut self, next: Digest) -> Result<Self, DomainError> {
        let current = *self.address.tls_root_sha256();
        self.tls_roots = AuthorityTlsRoots::new(vec![current, next])?;
        Ok(self)
    }

    pub fn with_leave_wake(mut self, wake: LeaveWake) -> Self {
        self.leave_wake = Some(wake);
        self
    }

    pub fn address(&self) -> &AuthorityAddress {
        &self.address
    }

    pub fn authority(&self) -> &Authority {
        &self.authority
    }

    pub async fn invite_as_authority(
        &self,
        enterprise: &EnterpriseId,
        organization_name: OrgName,
        expires_at_ms: Milliseconds,
        now_ms: u64,
    ) -> Answer {
        self.issue_invite(
            enterprise,
            &Actor::Authority,
            None,
            organization_name,
            expires_at_ms,
            now_ms,
        )
        .await
    }

    async fn issue_invite(
        &self,
        enterprise: &EnterpriseId,
        actor: &Actor,
        expected: Option<Revision>,
        organization_name: OrgName,
        expires_at_ms: Milliseconds,
        now_ms: u64,
    ) -> Answer {
        let Ok(issued_at_ms) = Milliseconds::new(now_ms) else {
            return error(ErrorCode::Malformed, "invalid clock reading");
        };
        let Ok(view_key) = self.signer.current_key().await else {
            return error(
                ErrorCode::Unavailable,
                "the authority's signing key is unavailable",
            );
        };
        let enterprise_name = match self.store.read(enterprise).await {
            Ok(Some(record)) => record.name().clone(),
            Ok(None) => return error(ErrorCode::UnknownEnterprise, "no such enterprise"),
            Err(_) => return unread(),
        };
        let invite = self.authority.ids().invite_id();
        let change = Change::Invite {
            invite: invite.clone(),
            organization_name: organization_name.clone(),
            expires_at_ms,
        };
        let (answer, conflict_code) = match expected {
            Some(revision) => (
                self.authority
                    .apply(enterprise, revision, actor, &change)
                    .await,
                ErrorCode::Conflict,
            ),
            None => (
                self.authority
                    .apply_current(enterprise, actor, &change)
                    .await,
                ErrorCode::Busy,
            ),
        };
        match answer {
            StoreAnswer::Committed(revision) => {
                let invite_ref = InviteRef::of(&invite);
                let token = InviteToken {
                    enterprise: enterprise.clone(),
                    enterprise_name,
                    invite,
                    organization_name,
                    expires_at_ms,
                    issued_at_ms,
                    authority: self.address.clone(),
                    view_key,
                };
                Answer::Invited {
                    revision,
                    invite: invite_ref,
                    token: Box::new(token),
                }
            }
            other => written(other, conflict_code, Target::Named),
        }
    }

    pub async fn answer(&self, caller: &Caller, call: Call, now_ms: u64) -> Answer {
        match (caller, call) {
            (
                Caller::Admin {
                    person, enterprise, ..
                },
                Call::Admin {
                    expected, change, ..
                },
            ) => {
                self.admin(enterprise, person, expected, change, now_ms)
                    .await
            }
            (Caller::Organization(organization), call) => {
                self.for_organization(organization, call, now_ms).await
            }
            (Caller::Admin { .. }, _) => not_for(caller),
        }
    }

    async fn admin(
        &self,
        enterprise: &EnterpriseId,
        person: &PersonId,
        expected: Revision,
        change: AdminChange,
        now_ms: u64,
    ) -> Answer {
        match change {
            AdminChange::Invite {
                organization_name,
                expires_at_ms,
            } => {
                self.issue_invite(
                    enterprise,
                    &Actor::Person(person.clone()),
                    Some(expected),
                    organization_name,
                    expires_at_ms,
                    now_ms,
                )
                .await
            }
            AdminChange::WithdrawInvite { invite: invite_ref } => {
                let record = match self.store.read(enterprise).await {
                    Ok(Some(record)) => record,
                    Ok(None) => return error(ErrorCode::UnknownEnterprise, "no such enterprise"),
                    Err(_) => return unread(),
                };
                let invite = record
                    .open_invite_by_ref(&invite_ref)
                    .map(|inv| inv.id().clone())
                    .unwrap_or_else(|| {
                        let base = format!("missing-{}", invite_ref.as_str());
                        let candidate = (0u32..1024)
                            .filter_map(|n| {
                                let raw = if n == 0 {
                                    base.clone()
                                } else {
                                    format!("{base}-{n}")
                                };
                                InviteId::new(raw).ok()
                            })
                            .find(|id| record.invite(id).is_none());
                        candidate.unwrap_or_else(|| self.authority.ids().invite_id())
                    });
                written(
                    self.authority
                        .apply(
                            enterprise,
                            expected,
                            &Actor::Person(person.clone()),
                            &Change::WithdrawInvite { invite },
                        )
                        .await,
                    ErrorCode::Conflict,
                    Target::Named,
                )
            }
            other => {
                let change = self.admin_change(other);
                let answer = self
                    .authority
                    .apply(
                        enterprise,
                        expected,
                        &Actor::Person(person.clone()),
                        &change,
                    )
                    .await;
                if matches!(
                    answer,
                    StoreAnswer::Committed(_) | StoreAnswer::Unchanged | StoreAnswer::Unavailable
                ) {
                    if let (Some(wake), Change::RemoveOrg { organization }) =
                        (&self.leave_wake, &change)
                    {
                        wake.arm(enterprise.clone(), organization.clone());
                    }
                }
                written(answer, ErrorCode::Conflict, Target::Named)
            }
        }
    }

    async fn for_organization(&self, caller: &OrganizationId, call: Call, now_ms: u64) -> Answer {
        match call {
            Call::View {
                organization,
                after,
            } => self.view(caller, &organization, after, now_ms).await,
            Call::Publish { publication } => {
                self.held_change(caller, Change::Publish { publication })
                    .await
            }
            Call::Join { acceptance } => {
                let enterprise = acceptance.enterprise.clone();
                let change = Change::Join { acceptance };
                written(
                    self.authority
                        .apply_current(&enterprise, &Actor::Organization(caller.clone()), &change)
                        .await,
                    ErrorCode::Busy,
                    Target::Named,
                )
            }
            Call::Leave { organization } => {
                self.held_change(caller, Change::Leave { organization })
                    .await
            }
            Call::Bind {
                binding,
                email,
                display_name,
            } => self.bind(caller, binding, email, display_name).await,
            Call::Offer {
                subject,
                offer_revision,
            } => {
                let change = Change::Offer {
                    resource_org: caller.clone(),
                    subject,
                    offer_revision,
                };
                self.held_change(caller, change).await
            }
            Call::WithdrawOffer {
                subject,
                offer_revision,
            } => {
                let change = Change::WithdrawOffer {
                    resource_org: caller.clone(),
                    subject,
                    offer_revision,
                };
                self.held_change(caller, change).await
            }
            Call::AdminPeople {
                person,
                query,
                after,
                standing,
            } => {
                self.admin_people(caller, &person, query.as_deref(), after.as_ref(), standing)
                    .await
            }
            Call::Admin { .. } => not_for(&Caller::Organization(caller.clone())),
        }
    }

    async fn admin_people(
        &self,
        via: &OrganizationId,
        person: &PersonId,
        query: Option<&str>,
        after: Option<&PersonId>,
        standing: Option<crate::domain::Standing>,
    ) -> Answer {
        if let Some(raw) = query {
            if raw.len() > MAX_ADMIN_PEOPLE_QUERY_BYTES {
                return error(ErrorCode::Malformed, "query");
            }
        }
        let enterprise = match self.holder(via).await {
            Ok(found) => found,
            Err(answer) => return answer,
        };
        let record = match self.store.read(&enterprise).await {
            Ok(Some(found)) => found,
            Ok(None) => return error(ErrorCode::UnknownEnterprise, "no such enterprise"),
            Err(_) => return unread(),
        };
        let Some(org_entry) = record.org(via) else {
            return refused(Refusal::NotPermitted);
        };
        if org_entry.state() == crate::domain::OrgState::Left
            || !record.members_of(via).contains(person)
        {
            return refused(Refusal::NotPermitted);
        }
        if !self
            .policy
            .may_list_people(&Actor::Person(person.clone()), &record)
        {
            return refused(Refusal::NotPermitted);
        }
        let needle = query
            .map(str::trim)
            .filter(|text| !text.is_empty())
            .map(str::to_lowercase);
        let active_orgs: Vec<(&OrganizationId, &OrgName)> = record
            .orgs()
            .filter(|row| row.state() != crate::domain::OrgState::Left)
            .map(|row| (row.organization(), row.name()))
            .collect();
        let mut people = Vec::new();
        let mut next_after = None;
        for entry in record.people() {
            if let Some(cursor) = after {
                if entry.id() <= cursor {
                    continue;
                }
            }
            if let Some(want) = standing {
                if entry.standing() != want {
                    continue;
                }
            }
            if let Some(needle) = &needle {
                let name_matches = entry
                    .display_name()
                    .as_str()
                    .to_lowercase()
                    .contains(needle);
                let email_matches = entry
                    .email()
                    .is_some_and(|email| email.as_str().to_lowercase().contains(needle));
                if !name_matches && !email_matches {
                    continue;
                }
            }
            if people.len() == MAX_ADMIN_PEOPLE_PAGE {
                next_after = people.last().map(|last: &AdminPerson| last.person.clone());
                break;
            }
            let organizations = active_orgs
                .iter()
                .filter(|(org_id, _)| record.members_of(org_id).contains(entry.id()))
                .map(|(org_id, org_name)| AdminPersonOrg {
                    organization: (*org_id).clone(),
                    name: (*org_name).clone(),
                })
                .collect();
            people.push(AdminPerson {
                person: entry.id().clone(),
                name: entry.display_name().clone(),
                email: entry.email().cloned(),
                standing: entry.standing(),
                organizations,
            });
        }
        Answer::People(AdminPeoplePage {
            people,
            after: next_after,
        })
    }

    async fn holder(&self, organization: &OrganizationId) -> Result<EnterpriseId, Answer> {
        match self.store.holder_of(organization).await {
            Ok(Some(enterprise)) => Ok(enterprise),
            Ok(None) => Err(error(
                ErrorCode::UnknownEnterprise,
                "the organization is not held",
            )),
            Err(_) => Err(unread()),
        }
    }

    async fn held_change(&self, caller: &OrganizationId, change: Change) -> Answer {
        let enterprise = match self.holder(caller).await {
            Ok(found) => found,
            Err(answer) => return answer,
        };
        let answer = self
            .authority
            .apply_current(&enterprise, &Actor::Organization(caller.clone()), &change)
            .await;
        if matches!(
            answer,
            StoreAnswer::Committed(_) | StoreAnswer::Unchanged | StoreAnswer::Unavailable
        ) {
            if let (Some(wake), Change::Leave { organization }) = (&self.leave_wake, &change) {
                wake.arm(enterprise, organization.clone());
            }
        }
        written(answer, ErrorCode::Busy, Target::Held)
    }

    fn admin_change(&self, change: AdminChange) -> Change {
        match change {
            AdminChange::Invite { .. } | AdminChange::WithdrawInvite { .. } => {
                unreachable!("invite and withdraw_invite are handled in AuthorityCalls::admin")
            }
            AdminChange::RemoveOrg { organization } => Change::RemoveOrg { organization },
            AdminChange::SetPolicy { policy } => Change::SetPolicy { policy },
            AdminChange::SetIdentity { identity } => Change::SetIdentity { identity },
            AdminChange::SetAdmins { admins } => Change::SetAdmins { admins },
            AdminChange::Rename {
                person,
                display_name,
            } => Change::Rename {
                person,
                display_name,
            },
            AdminChange::Suspend { person } => Change::Suspend { person },
            AdminChange::Restore { person } => Change::Restore { person },
            AdminChange::Remove { person } => Change::Remove { person },
            AdminChange::RecoverAdmin {
                organization,
                person,
            } => Change::RecoverAdmin {
                organization,
                person,
            },
        }
    }

    async fn view(
        &self,
        caller: &OrganizationId,
        organization: &OrganizationId,
        after: Option<HeldMark>,
        now_ms: u64,
    ) -> Answer {
        let enterprise = match self.holder(caller).await {
            Ok(found) => found,
            Err(answer) => return answer,
        };
        let record = match self.store.read(&enterprise).await {
            Ok(Some(record)) => record,
            Ok(None) | Err(_) => return unread(),
        };
        let actor = Actor::Organization(caller.clone());
        if !self.policy.may_view(&actor, organization, &record) {
            return refused(Refusal::NotPermitted);
        }
        match self.feed.view(organization, after, now_ms).await {
            ViewAnswer::View(view) => {
                match self
                    .signer
                    .sign(view.with_authority_tls_roots(self.tls_roots.clone()))
                    .await
                {
                    Ok(signed) => Answer::View(signed),
                    Err(_) => error(
                        ErrorCode::Unavailable,
                        "the authority could not sign the view",
                    ),
                }
            }
            ViewAnswer::NotModified => Answer::NotModified,
            ViewAnswer::NotHeld => {
                error(ErrorCode::UnknownEnterprise, "the organization is not held")
            }
            ViewAnswer::Unavailable => unread(),
        }
    }

    async fn bind(
        &self,
        caller: &OrganizationId,
        binding: Binding,
        email: Option<VerifiedEmail>,
        display_name: PersonName,
    ) -> Answer {
        let enterprise = match self.holder(caller).await {
            Ok(found) => found,
            Err(answer) => return answer,
        };
        let actor = Actor::Organization(caller.clone());
        match self
            .authority
            .bind(&enterprise, &actor, binding, email, display_name)
            .await
        {
            Ok((person, revision)) => Answer::Bound { person, revision },
            Err(BindAnswer::Refused(refusal)) => refused(refusal),
            Err(BindAnswer::Busy) => error(ErrorCode::Busy, "retries ran out under contention"),
            Err(BindAnswer::UnknownEnterprise) => error(
                ErrorCode::Unavailable,
                "the enterprise holding the organization changed before the change committed",
            ),
            Err(BindAnswer::Unavailable) => unwritten(),
        }
    }
}
