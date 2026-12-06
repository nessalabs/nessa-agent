use super::directory_feed::{ApplyOutcome, DirectoryFeed, FollowDirectory};
use super::hosted_people::{HostedAct, HostedPeople, HostedPeopleError, InviteRequest};
use super::identity_verifier::{
    ExternalMembers, ExternalRole, HostedCredentials, IdentityVerifier, ListingNudge,
    MembershipSource,
};
use super::people_admin::PersonAdmin;
use super::ports::{AccessError, AccessReader, Clock, CredentialEvidence, CredentialVerifier};
use crate::domain::{
    AudienceId, CredentialId, MembershipRole, NormalizedEmail, PersonName, PrincipalId,
};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;

pub const CONTRACT_NOW: u64 = 1_800_000_000;
const TOKEN_LIFETIME: u64 = 300;
const ISSUED_AT: u64 = CONTRACT_NOW - 10;
const RESYNC_SKEW: u64 = 60;
const POLLS_TO_SETTLE: usize = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProviderRole {
    Admin,
    Member,
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tenant {
    Own,
    Other,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TokenRequest<'a> {
    pub subject: &'a str,
    pub role: ProviderRole,
    pub tenant: Tenant,
    pub name: Option<&'a str>,
    pub email: Option<&'a str>,
    pub issued_at: u64,
    pub expires_at: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProviderChange<'a> {
    Member {
        role: ProviderRole,
        name: Option<&'a str>,
    },
    Removed,
}

#[derive(Clone)]
pub struct HostedStore {
    pub members: Arc<dyn ExternalMembers>,
    pub access: Arc<dyn AccessReader>,
    pub people: Arc<dyn HostedPeople>,
    pub names: Arc<dyn PersonAdmin>,
    pub audience: AudienceId,
}

pub trait ProviderHarness: Send + Sync {
    fn source(&self) -> MembershipSource;
    fn verifier(&self) -> Arc<dyn IdentityVerifier>;
    fn feed(&self) -> Option<Arc<dyn DirectoryFeed>>;
    fn organization(&self) -> String;
    fn mint(&self, request: &TokenRequest<'_>) -> Option<CredentialEvidence>;
    fn change(&self, subject: &str, change: ProviderChange<'_>);
    fn store(&self) -> HostedStore;
}

struct FixedClock;

impl Clock for FixedClock {
    fn unix_milliseconds(&self) -> u64 {
        CONTRACT_NOW * 1000
    }
}

#[derive(Default)]
struct CountedNudge(AtomicUsize);

impl ListingNudge for CountedNudge {
    fn nudge(&self) {
        self.0.fetch_add(1, Ordering::SeqCst);
    }
}

struct World<'a> {
    harness: &'a dyn ProviderHarness,
    store: HostedStore,
    source: MembershipSource,
    nudges: Arc<CountedNudge>,
    operator: PrincipalId,
}

struct Person<'a> {
    subject: &'a str,
    role: ProviderRole,
    name: Option<&'a str>,
    email: &'a str,
}

fn invited(role: ProviderRole) -> ExternalRole {
    match role {
        ProviderRole::Admin => ExternalRole::Admin,
        ProviderRole::Member | ProviderRole::Unknown => ExternalRole::Member,
    }
}

impl World<'_> {
    fn hosted(&self, epoch: u64) -> HostedCredentials {
        HostedCredentials {
            identity: self.harness.verifier(),
            members: self.store.members.clone(),
            clock: Arc::new(FixedClock),
            epoch,
            source: self.source,
            nudge: Some(self.nudges.clone()),
            caught_up: Arc::new(AtomicBool::new(true)),
        }
    }

    fn act(&self, epoch: u64) -> HostedAct {
        HostedAct {
            by: self.operator.clone(),
            epoch,
            at: CONTRACT_NOW,
            source: self.source,
        }
    }

    fn token(
        &self,
        person: &Person<'_>,
        tenant: Tenant,
        issued_at: u64,
    ) -> Option<CredentialEvidence> {
        self.harness.mint(&TokenRequest {
            subject: person.subject,
            role: person.role,
            tenant,
            name: person.name,
            email: Some(person.email),
            issued_at,
            expires_at: CONTRACT_NOW + TOKEN_LIFETIME,
        })
    }

    async fn sign_in(&self, person: &Person<'_>, epoch: u64) -> Result<CredentialId, AccessError> {
        self.sign_in_issued(person, epoch, ISSUED_AT).await
    }

    async fn sign_in_issued(
        &self,
        person: &Person<'_>,
        epoch: u64,
        issued_at: u64,
    ) -> Result<CredentialId, AccessError> {
        let token = self
            .token(person, Tenant::Own, issued_at)
            .expect("the provider issues a token for its own tenant");
        self.hosted(epoch)
            .verify(&token, &self.store.audience)
            .await
            .map(|verified| verified.credential_id)
    }

    async fn poll(&self, epoch: u64) -> Option<ApplyOutcome> {
        let feed = self.harness.feed()?;
        let organization = self.harness.organization();
        for _ in 0..POLLS_TO_SETTLE {
            let report = FollowDirectory {
                feed: feed.as_ref(),
                members: self.store.members.as_ref(),
                organization: &organization,
                epoch,
            }
            .poll(CONTRACT_NOW)
            .await
            .expect("the provider's directory answers");
            if report.refused.is_some() {
                return report.refused;
            }
            if report.applied == 0 && !report.resynced {
                return None;
            }
        }
        panic!("the directory never settled");
    }

    async fn enroll(&self, person: &Person<'_>, epoch: u64) {
        match self.source {
            MembershipSource::Feed | MembershipSource::Listing => {
                self.harness.change(
                    person.subject,
                    ProviderChange::Member {
                        role: person.role,
                        name: person.name,
                    },
                );
                assert_eq!(self.poll(epoch).await, None);
            }
            MembershipSource::Roster => {
                self.store
                    .people
                    .invite(
                        InviteRequest {
                            email: NormalizedEmail::parse(person.email).unwrap(),
                            role: invited(person.role),
                            display_name: None,
                        },
                        &self.act(epoch),
                    )
                    .await
                    .unwrap();
            }
            MembershipSource::Token => {}
        }
    }

    async fn standing(&self, credential: &CredentialId) -> (bool, MembershipRole, PrincipalId) {
        let snapshot = self.store.access.read(credential).await.unwrap();
        (
            snapshot.membership.is_active(),
            snapshot.membership.role(),
            snapshot.membership.principal_id().clone(),
        )
    }

    async fn name(&self, credential: &CredentialId) -> Option<PersonName> {
        let snapshot = self.store.access.read(credential).await.unwrap();
        let person = snapshot.membership.principal_id().clone();
        self.store
            .names
            .names(
                snapshot.membership.organization_id(),
                std::slice::from_ref(&person),
            )
            .await
            .unwrap()
            .remove(&person)
    }
}

const MEMBER: Person<'static> = Person {
    subject: "contract_member",
    role: ProviderRole::Member,
    name: Some("Mary Member"),
    email: "Mary.Member@Example.com",
};
const ADMIN: Person<'static> = Person {
    subject: "contract_admin",
    role: ProviderRole::Admin,
    name: Some("Ada Admin"),
    email: "ada.admin@example.com",
};
const ODD: Person<'static> = Person {
    subject: "contract_odd_role",
    role: ProviderRole::Unknown,
    name: None,
    email: "odd.role@example.com",
};
const STRANGER: Person<'static> = Person {
    subject: "contract_stranger",
    role: ProviderRole::Admin,
    name: None,
    email: "stranger@example.com",
};
const LATE: Person<'static> = Person {
    subject: "contract_late",
    role: ProviderRole::Member,
    name: None,
    email: "late@example.com",
};
const UNSEEN: Person<'static> = Person {
    subject: "contract_unseen",
    role: ProviderRole::Member,
    name: None,
    email: "unseen@example.com",
};

async fn members_admins_and_names(world: &World<'_>) -> CredentialId {
    world.enroll(&MEMBER, 1).await;
    let member = world.sign_in(&MEMBER, 1).await.unwrap();
    let (active, role, _) = world.standing(&member).await;
    assert!(active, "a member signs in");
    assert_eq!(role, MembershipRole::Member);
    assert_eq!(
        world.name(&member).await.as_ref().map(PersonName::as_str),
        Some("Mary Member"),
        "a name arrives"
    );
    assert_eq!(
        world.sign_in(&MEMBER, 1).await.as_ref(),
        Ok(&member),
        "one credential per person"
    );

    world.enroll(&ADMIN, 1).await;
    let admin = world.sign_in(&ADMIN, 1).await.unwrap();
    assert_eq!(
        world.standing(&admin).await.1,
        MembershipRole::Admin,
        "an admin is an admin"
    );

    world.enroll(&ODD, 1).await;
    let odd = world.sign_in(&ODD, 1).await.unwrap();
    assert_eq!(
        world.standing(&odd).await.1,
        MembershipRole::Member,
        "an unknown role is a member"
    );
    member
}

async fn strangers_stay_out(world: &World<'_>) {
    if let Some(token) = world.token(&MEMBER, Tenant::Other, ISSUED_AT) {
        assert_eq!(
            world
                .hosted(1)
                .verify(&token, &world.store.audience)
                .await
                .map(|verified| verified.credential_id),
            Err(AccessError::InvalidCredential),
            "a token for another tenant is refused"
        );
    }
    let nudged = world.nudges.0.load(Ordering::SeqCst);
    let answer = world.sign_in(&STRANGER, 1).await;
    match world.source {
        MembershipSource::Token => {
            assert!(answer.is_ok(), "a token creates the person");
        }
        MembershipSource::Feed => {
            assert_eq!(
                answer,
                Err(AccessError::Unavailable),
                "a token from before the member list was read creates nobody"
            );
            assert!(
                world
                    .sign_in_issued(&STRANGER, 1, CONTRACT_NOW + RESYNC_SKEW)
                    .await
                    .is_ok(),
                "a fresh token creates the person"
            );
        }
        MembershipSource::Roster => {
            assert_eq!(
                answer,
                Err(AccessError::InactiveMembership),
                "nobody is let in without an invite"
            );
        }
        MembershipSource::Listing => {
            assert_eq!(answer, Err(AccessError::Unavailable), "try again");
            assert_eq!(
                world.nudges.0.load(Ordering::SeqCst),
                nudged + 1,
                "a sign-in the list has not shown nudges the loop"
            );
            world.harness.change(
                STRANGER.subject,
                ProviderChange::Member {
                    role: STRANGER.role,
                    name: None,
                },
            );
            assert_eq!(world.poll(1).await, None);
            assert!(world.sign_in(&STRANGER, 1).await.is_ok());
        }
    }
}

async fn removal_ends_access_and_return_keeps_the_person(world: &World<'_>, member: &CredentialId) {
    let (_, _, principal) = world.standing(member).await;
    match world.source {
        MembershipSource::Feed | MembershipSource::Listing => {
            world
                .harness
                .change(MEMBER.subject, ProviderChange::Removed);
            assert_eq!(world.poll(1).await, None);
        }
        MembershipSource::Roster => {
            world
                .store
                .people
                .remove(&principal, &world.act(1))
                .await
                .unwrap();
        }
        MembershipSource::Token => {
            let token = world.token(&MEMBER, Tenant::Own, ISSUED_AT).unwrap();
            assert!(
                world
                    .harness
                    .verifier()
                    .verify(&token, CONTRACT_NOW + TOKEN_LIFETIME)
                    .await
                    .is_err(),
                "without a directory access ends when the last token expires"
            );
            return;
        }
    }
    assert!(
        !world.standing(member).await.0,
        "a removed person's open session ends at its next re-check"
    );
    assert_eq!(
        world.sign_in(&MEMBER, 1).await,
        Err(AccessError::InactiveMembership),
        "a token alone never brings a removed person back"
    );
    world.enroll(&MEMBER, 1).await;
    assert_eq!(
        world.sign_in(&MEMBER, 1).await.as_ref(),
        Ok(member),
        "a person added again gets the same credential"
    );
    let (active, _, again) = world.standing(member).await;
    assert!(active);
    assert_eq!(again, principal, "and the same principal");
}

async fn a_deposed_leader_writes_nothing(world: &World<'_>) {
    world.enroll(&LATE, 2).await;
    if world.source == MembershipSource::Token {
        assert!(world.sign_in(&LATE, 2).await.is_ok());
    }
    match world.source {
        MembershipSource::Feed | MembershipSource::Listing => {
            world.harness.change(ADMIN.subject, ProviderChange::Removed);
            assert_eq!(world.poll(1).await, Some(ApplyOutcome::Deposed));
            assert_eq!(world.poll(2).await, None);
        }
        MembershipSource::Roster => {
            let waiting = world
                .store
                .people
                .list_invites(&world.act(2))
                .await
                .expect("a roster lists its invites");
            let late = waiting
                .iter()
                .find(|invite| invite.email.as_str() == LATE.email)
                .expect("the invite waits");
            assert_eq!(
                world.store.people.withdraw(&late.id, &world.act(1)).await,
                Err(HostedPeopleError::Deposed)
            );
        }
        MembershipSource::Token => {}
    }
    let unseen = match world.source {
        MembershipSource::Token => &UNSEEN,
        MembershipSource::Feed | MembershipSource::Listing | MembershipSource::Roster => &LATE,
    };
    assert_eq!(
        world.sign_in(unseen, 1).await,
        Err(AccessError::Unavailable),
        "a deposed leader admits nobody new"
    );
    assert!(world.sign_in(unseen, 2).await.is_ok());
}

pub async fn identity_provider_contract(harness: &dyn ProviderHarness) {
    let world = World {
        harness,
        store: harness.store(),
        source: harness.source(),
        nudges: Arc::new(CountedNudge::default()),
        operator: PrincipalId::new("contract-operator").unwrap(),
    };
    assert_eq!(world.poll(1).await, None);
    let member = members_admins_and_names(&world).await;
    strangers_stay_out(&world).await;
    removal_ends_access_and_return_keeps_the_person(&world, &member).await;
    a_deposed_leader_writes_nothing(&world).await;
}
