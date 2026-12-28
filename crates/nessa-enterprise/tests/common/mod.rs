#![allow(dead_code)]

use nessa_auth::application::ports::Clock;
use nessa_auth::{domain::GroupId, domain::GroupName, domain::OrganizationId, domain::PersonName};
use nessa_auth_pairing::domain::pairing::DeviceKey;
use nessa_enterprise::domain::{
    Binding, ClientId, EnterpriseId, EnterpriseName, EnterpriseOfOne, EnterpriseRecord, Founder,
    IdentitySource, InviteId, Issuer, MembershipSource, OrgKeys, OrgName, OrgPolicy,
    OrgPublication, PersonId, PublicationParts, ServedEnterprise, ShareSubject, Subject,
};
use nessa_types::http_origin::HttpOrigin;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicU64, Ordering};

#[derive(Default)]
pub struct TestClock(AtomicU64);

impl TestClock {
    pub fn set(&self, now_ms: u64) {
        self.0.store(now_ms, Ordering::SeqCst);
    }
}

impl Clock for TestClock {
    fn unix_milliseconds(&self) -> u64 {
        self.0.load(Ordering::SeqCst)
    }
}

pub const ISSUER: &str = "https://sign-in.example";
pub const CLIENT: &str = "nessa";

pub fn enterprise(name: &str) -> EnterpriseId {
    EnterpriseId::new(name).unwrap()
}

pub fn org(name: &str) -> OrganizationId {
    OrganizationId::new(name).unwrap()
}

pub fn person(seed: u8) -> PersonId {
    PersonId::from_bytes([seed; 17])
}

pub fn invite(name: &str) -> InviteId {
    InviteId::new(name).unwrap()
}

pub fn group(name: &str) -> GroupId {
    GroupId::new(name).unwrap()
}

pub fn named(name: &str) -> PersonName {
    PersonName::new(name).unwrap()
}

pub fn binding(subject: &str) -> Binding {
    Binding {
        issuer: Issuer::new(ISSUER).unwrap(),
        client: ClientId::new(CLIENT).unwrap(),
        subject: Subject::new(subject).unwrap(),
    }
}

pub fn foreign_binding(subject: &str) -> Binding {
    Binding {
        issuer: Issuer::new("https://other.example").unwrap(),
        client: ClientId::new(CLIENT).unwrap(),
        subject: Subject::new(subject).unwrap(),
    }
}

pub fn identity() -> IdentitySource {
    IdentitySource {
        issuer: Issuer::new(ISSUER).unwrap(),
        client: ClientId::new(CLIENT).unwrap(),
        membership: MembershipSource::TokenClaim,
    }
}

pub fn foreign_identity() -> IdentitySource {
    IdentitySource {
        issuer: Issuer::new("https://other.example").unwrap(),
        ..identity()
    }
}

pub fn key(seed: u8) -> DeviceKey {
    DeviceKey::new([seed; DeviceKey::LENGTH])
}

pub fn keys(seed: u8) -> OrgKeys {
    OrgKeys::new(vec![key(seed)]).unwrap()
}

pub fn served(id: &str, founder: PersonId, founder_subject: &str) -> EnterpriseRecord {
    EnterpriseRecord::served(ServedEnterprise {
        id: enterprise(id),
        name: EnterpriseName::new("Acme").unwrap(),
        identity: identity(),
        founder: Some(Founder {
            person: founder,
            binding: binding(founder_subject),
            email: None,
            display_name: named("Founder"),
        }),
    })
}

pub fn of_one(id: &str, organization: &OrganizationId, seed: u8) -> EnterpriseRecord {
    EnterpriseRecord::of_one(EnterpriseOfOne {
        id: enterprise(id),
        name: EnterpriseName::new(organization.as_str()).unwrap(),
        identity: identity(),
        organization: organization.clone(),
        organization_name: OrgName::new(organization.as_str()).unwrap(),
        keys: keys(seed),
        origin: None,
    })
}

pub struct Published {
    pub revision: u64,
    pub policy: Option<OrgPolicy>,
    pub members: Vec<PersonId>,
    pub admins: Vec<PersonId>,
    pub teams: Vec<(GroupId, Vec<PersonId>)>,
    pub needs: Vec<ShareSubject>,
    pub origin: Option<HttpOrigin>,
}

impl Published {
    pub fn new(revision: u64) -> Self {
        Self {
            revision,
            policy: None,
            members: Vec::new(),
            admins: Vec::new(),
            teams: Vec::new(),
            needs: Vec::new(),
            origin: None,
        }
    }

    pub fn build(self, organization: &OrganizationId, seed: u8) -> OrgPublication {
        let teams: BTreeMap<GroupId, GroupName> = self
            .teams
            .iter()
            .map(|(id, _)| (id.clone(), team_name(id)))
            .collect();
        let team_members = self
            .teams
            .into_iter()
            .map(|(id, members)| (id, members.into_iter().collect::<BTreeSet<_>>()))
            .collect();
        OrgPublication::new(PublicationParts {
            organization: organization.clone(),
            revision: self.revision,
            policy: self.policy,
            members: self.members.into_iter().collect(),
            admins: self.admins.into_iter().collect(),
            teams,
            team_members,
            needs: self.needs.into_iter().collect(),
            keys: keys(seed),
            origin: self.origin,
        })
        .unwrap()
    }
}

pub fn team_name(group: &GroupId) -> GroupName {
    GroupName::new(format!("Team {}", group.as_str())).unwrap()
}
