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
    fn manages_people(&self) -> bool {
        false
    }
    fn accept_invite(&self, _email: &str) -> Option<String> {
        None
    }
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
            enterprise: std::sync::RwLock::new(None),
            client_id: String::new(),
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

const INVITED_EMAIL: &str = "ivy.invited@example.com";
const WITHDRAWN_EMAIL: &str = "withdrawn@example.com";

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

fn asks(address: &str, role: ExternalRole, name: Option<&str>) -> InviteRequest {
    InviteRequest {
        email: NormalizedEmail::parse(address).unwrap(),
        role,
        display_name: name.map(|name| PersonName::new(name).unwrap()),
    }
}

async fn the_roster_keeps_its_only_admin(world: &World<'_>) {
    let admin = world.sign_in(&ADMIN, 1).await.unwrap();
    let (_, _, principal) = world.standing(&admin).await;
    let people = world.store.people.as_ref();
    assert_eq!(
        people.remove(&principal, &world.act(1)).await,
        Err(HostedPeopleError::LastAdmin),
        "the only admin is not removed"
    );
    assert_eq!(
        people
            .set_role(&principal, ExternalRole::Member, &world.act(1))
            .await,
        Err(HostedPeopleError::LastAdmin),
        "nor made a member"
    );
    let (active, role, _) = world.standing(&admin).await;
    assert!(active);
    assert_eq!(role, MembershipRole::Admin);
}

async fn only_a_managing_source_takes_an_admins_word(world: &World<'_>) {
    assert_eq!(
        world
            .store
            .people
            .invite(
                asks("refused@example.com", ExternalRole::Member, None),
                &world.act(1)
            )
            .await,
        Err(HostedPeopleError::ManagedByProvider),
        "people are added at the provider"
    );
    assert_eq!(
        world.store.people.list_invites(&world.act(1)).await,
        Err(HostedPeopleError::ManagedByProvider)
    );
}

async fn the_provider_manages_people(world: &World<'_>) {
    let people = world.store.people.as_ref();
    let act = world.act(1);
    let invite = people
        .invite(
            asks(INVITED_EMAIL, ExternalRole::Admin, Some("Ivy Invited")),
            &act,
        )
        .await
        .expect("the provider takes the invite");
    let waiting = people.list_invites(&act).await.unwrap();
    assert!(
        waiting.iter().any(|each| each.id == invite
            && each.email.as_str() == INVITED_EMAIL
            && each.role == ExternalRole::Admin),
        "the invite waits at the provider"
    );
    assert_eq!(
        people
            .invite(
                asks(INVITED_EMAIL, ExternalRole::Admin, Some("Ivy Invited")),
                &act
            )
            .await
            .as_ref(),
        Ok(&invite),
        "asking again is the same invite"
    );
    assert_eq!(world.poll(1).await, None, "an invite is not a member");

    let subject = world
        .harness
        .accept_invite(INVITED_EMAIL)
        .expect("the invited person signs in at the provider");
    assert_eq!(world.poll(1).await, None);
    let invited = Person {
        subject: &subject,
        role: ProviderRole::Admin,
        name: Some("Ivy Invited"),
        email: INVITED_EMAIL,
    };
    let credential = world.sign_in(&invited, 1).await.unwrap();
    let (active, role, principal) = world.standing(&credential).await;
    assert!(active, "an invite then a sign-in works");
    assert_eq!(role, MembershipRole::Admin);
    assert!(
        !people
            .list_invites(&act)
            .await
            .unwrap()
            .iter()
            .any(|each| each.id == invite),
        "an invite that was taken up no longer waits"
    );
    assert_eq!(
        people.withdraw(&invite, &act).await,
        Err(HostedPeopleError::NotFound),
        "a member is not withdrawn as an invite"
    );

    people
        .set_role(&principal, ExternalRole::Member, &act)
        .await
        .unwrap();
    assert_eq!(world.poll(1).await, None);
    assert_eq!(world.standing(&credential).await.1, MembershipRole::Member);

    assert_eq!(
        people.remove(&principal, &world.act(0)).await,
        Err(HostedPeopleError::Deposed),
        "a deposed leader asks the provider for nothing"
    );
    assert_eq!(world.poll(1).await, None);
    assert!(world.standing(&credential).await.0);

    people.remove(&principal, &act).await.unwrap();
    assert!(
        world.standing(&credential).await.0,
        "only the next list changes standing"
    );
    assert_eq!(world.poll(1).await, None);
    assert!(
        !world.standing(&credential).await.0,
        "a removal ends the session"
    );
    people.remove(&principal, &act).await.unwrap();
    assert_eq!(
        people.set_role(&principal, ExternalRole::Admin, &act).await,
        Err(HostedPeopleError::Conflict),
        "a removed person takes no role"
    );

    people
        .restore(&principal, ExternalRole::Admin, &act)
        .await
        .unwrap();
    assert_eq!(world.poll(1).await, None);
    let (active, role, again) = world.standing(&credential).await;
    assert!(active, "a restored person is let in again");
    assert_eq!(role, MembershipRole::Admin);
    assert_eq!(again, principal, "as the same principal");
    assert_eq!(
        people.restore(&principal, ExternalRole::Admin, &act).await,
        Err(HostedPeopleError::Conflict),
        "only a removed person is restored"
    );

    let other = people
        .invite(asks(WITHDRAWN_EMAIL, ExternalRole::Member, None), &act)
        .await
        .unwrap();
    people.withdraw(&other, &act).await.unwrap();
    assert!(people.list_invites(&act).await.unwrap().is_empty());
    assert_eq!(
        people.withdraw(&other, &act).await,
        Err(HostedPeopleError::NotFound)
    );
    assert_eq!(world.harness.accept_invite(WITHDRAWN_EMAIL), None);
    assert_eq!(
        people
            .remove(&PrincipalId::new("contract-nobody").unwrap(), &act)
            .await,
        Err(HostedPeopleError::NotFound)
    );
    assert_eq!(world.poll(1).await, None);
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
    if harness.manages_people() {
        the_provider_manages_people(&world).await;
    } else if world.source == MembershipSource::Roster {
        the_roster_keeps_its_only_admin(&world).await;
    } else {
        only_a_managing_source_takes_an_admins_word(&world).await;
    }
    a_deposed_leader_writes_nothing(&world).await;
}
