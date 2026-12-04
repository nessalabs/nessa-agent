use super::*;
use crate::application::{
    org_link::{OrgLink, OrgLinkParts},
    ports::PortFuture,
};
use crate::domain::{
    org_statement::{OrgStatement, StatementBody},
    GroupId,
};
use std::{
    future::Future,
    task::{Context, Poll, Waker},
};

const NOW: u64 = 1_000_000;

fn ready<T>(future: impl Future<Output = T>) -> T {
    match std::pin::pin!(future).poll(&mut Context::from_waker(Waker::noop())) {
        Poll::Ready(value) => value,
        Poll::Pending => panic!("pending"),
    }
}

fn key(byte: u8) -> DeviceKey {
    DeviceKey::new([byte; DeviceKey::LENGTH])
}

struct Linked(Option<OrgLink>);
impl OrgLinks for Linked {
    fn current(&self) -> PortFuture<'_, Option<OrgLink>, AccessError> {
        let link = self.0.clone();
        Box::pin(async move { Ok(link) })
    }
}

struct Now;
impl Clock for Now {
    fn unix_milliseconds(&self) -> u64 {
        NOW
    }
}

fn acme() -> Linked {
    Linked(OrgLink::restore(OrgLinkParts {
        organization: OrganizationId::new("acme").unwrap(),
        organization_name: "Acme".to_owned(),
        keys: vec![key(1)],
        registration: "sealed".to_owned(),
        registration_issued_at_ms: 1,
        registered_until_ms: 2,
        relay: None,
    }))
}

fn statement(issued: u64, revision: u64) -> VerifiedStatement {
    VerifiedStatement::signature_checked(
        OrgStatement::new(
            OrganizationId::new("acme").unwrap(),
            key(1),
            issued,
            issued + 60_000,
            StatementBody::GuestSession {
                person: PrincipalId::new("kai").unwrap(),
                guest_key: key(5),
                gateway_key: key(9),
                groups: vec![GroupId::new("platform").unwrap()],
                registry_revision: revision,
            },
        )
        .unwrap(),
        String::new(),
    )
}

fn enter(
    links: &Linked,
    statement: &VerifiedStatement,
    proved: u8,
    held: Option<&GuestSession>,
) -> Result<GuestSession, GuestRefusal> {
    ready(
        EnterGuestSession {
            links,
            clock: &Now,
            this_gateway: &key(9),
            organization: &OrganizationId::new("personal").unwrap(),
            audience: &AudienceId::new("gateway-p").unwrap(),
        }
        .execute(statement, &key(proved), held),
    )
}

#[test]
fn a_guest_enters_as_the_org_qualified_person_of_this_gateways_organization() {
    let session = enter(&acme(), &statement(NOW, 3), 5, None).unwrap();
    let context = session.identity().context();
    assert_eq!(context.principal_id().as_str(), "org:acme/kai");
    assert_eq!(context.organization_id().as_str(), "personal");
    assert_eq!(
        context.credential_id().as_str(),
        format!("guest:{}", key(5).hex())
    );
    assert_eq!(session.identity().expires_at(), Some((NOW + 60_000) / 1000));
    assert_eq!(session.facts().qualified_groups(), ["org:acme/platform"]);
}

#[test]
fn an_unlinked_gateway_admits_no_guest() {
    assert_eq!(
        enter(&Linked(None), &statement(NOW, 3), 5, None),
        Err(GuestRefusal::NotLinked)
    );
}

#[test]
fn a_refresh_must_be_newer_and_for_the_same_key() {
    let held = enter(&acme(), &statement(NOW, 3), 5, None).unwrap();
    assert_eq!(
        enter(&acme(), &statement(NOW, 3), 5, Some(&held)),
        Err(GuestRefusal::Statement(StatementRefusal::Older))
    );
    assert_eq!(
        enter(&acme(), &statement(NOW, 4), 6, Some(&held)),
        Err(GuestRefusal::Statement(StatementRefusal::OtherKey))
    );
    assert!(enter(&acme(), &statement(NOW, 4), 5, Some(&held)).is_ok());
}
