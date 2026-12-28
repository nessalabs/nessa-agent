use super::*;
use crate::domain::org_statement::{OrgStatement, StatementBody};

fn key(byte: u8) -> DeviceKey {
    DeviceKey::new([byte; DeviceKey::LENGTH])
}

fn org(id: &str) -> OrganizationId {
    OrganizationId::new(id).unwrap()
}

fn registration(signer: u8, gateway: u8, owner: &str, issued: u64) -> VerifiedStatement {
    VerifiedStatement::signature_checked(
        OrgStatement::new(
            org("acme"),
            key(signer),
            issued,
            issued + 60_000,
            StatementBody::GatewayRegistration {
                gateway_key: key(gateway),
                owner: PrincipalId::new(owner).unwrap(),
            },
        )
        .unwrap(),
        format!("sealed-{issued}"),
    )
}

fn link(
    statement: &VerifiedStatement,
    name: &str,
    held: Option<&OrgLink>,
) -> Result<OrgLink, LinkRefusal> {
    renew(statement, name, held, None)
}

fn renew(
    statement: &VerifiedStatement,
    name: &str,
    held: Option<&OrgLink>,
    renews: Option<u64>,
) -> Result<OrgLink, LinkRefusal> {
    let saurav = PrincipalId::new("saurav").unwrap();
    let held = held.map(|link| HeldLink {
        link,
        owner: &saurav,
    });
    LinkOrg {
        this_gateway: &key(9),
        now_ms: 1_000,
        renews,
    }
    .execute(
        org("acme"),
        name.to_owned(),
        vec![key(1)],
        statement,
        Some("wss://relay.acme.test".to_owned()),
        held,
    )
}

#[test]
fn a_registration_for_this_gateway_and_owner_links() {
    let linked = link(&registration(1, 9, "saurav", 1_000), "Acme", None).unwrap();
    assert_eq!(linked.organization().as_str(), "acme");
    assert_eq!(linked.registration(), "sealed-1000");
    assert_eq!(linked.registered_until_ms(), 61_000);
    assert_eq!(linked.renew_from_ms(), 31_000);
    assert_eq!(linked.relay(), Some("wss://relay.acme.test"));
    assert_eq!(OrgLink::restore(linked.parts()), Some(linked));
}

#[test]
fn each_mismatch_is_refused() {
    assert_eq!(
        link(&registration(2, 9, "saurav", 1_000), "Acme", None),
        Err(LinkRefusal::Statement(StatementRefusal::UnknownSigner))
    );
    assert_eq!(
        link(&registration(1, 8, "saurav", 1_000), "Acme", None),
        Err(LinkRefusal::Statement(StatementRefusal::OtherGateway))
    );
    assert_eq!(
        link(&registration(1, 9, "saurav", 1_000), " ", None),
        Err(LinkRefusal::Malformed)
    );
}

#[test]
fn a_relink_needs_a_newer_registration() {
    let held = link(&registration(1, 9, "saurav", 1_000), "Acme", None).unwrap();
    assert_eq!(
        link(&registration(1, 9, "saurav", 1_000), "Acme", Some(&held)),
        Err(LinkRefusal::Statement(StatementRefusal::Older))
    );
    assert!(link(&registration(1, 9, "saurav", 1_001), "Acme", Some(&held)).is_ok());
}

#[test]
fn a_linked_gateway_relinks_only_to_the_same_person_of_the_same_organization() {
    let held = link(&registration(1, 9, "saurav", 1_000), "Acme", None).unwrap();
    assert_eq!(
        link(&registration(1, 9, "kai", 1_001), "Acme", Some(&held)),
        Err(LinkRefusal::OtherPerson)
    );
    let saurav = PrincipalId::new("saurav").unwrap();
    let kai = PrincipalId::new("kai").unwrap();
    let holding = Some(HeldLink {
        link: &held,
        owner: &saurav,
    });
    assert_eq!(may_hold(holding, &org("acme"), &saurav), Ok(()));
    assert_eq!(
        may_hold(holding, &org("acme"), &kai),
        Err(LinkRefusal::OtherPerson)
    );
    assert_eq!(
        may_hold(holding, &org("other"), &saurav),
        Err(LinkRefusal::OtherOrganization)
    );
    assert_eq!(may_hold(None, &org("other"), &kai), Ok(()));
}

#[test]
fn a_renewal_links_only_while_the_link_it_renews_is_held() {
    let held = link(&registration(1, 9, "saurav", 1_000), "Acme", None).unwrap();
    let newer = registration(1, 9, "saurav", 1_001);
    assert!(renew(
        &newer,
        "Acme",
        Some(&held),
        Some(held.registered_until_ms())
    )
    .is_ok());
    assert_eq!(
        renew(&newer, "Acme", None, Some(held.registered_until_ms())),
        Err(LinkRefusal::Changed)
    );
    let other = link(&registration(1, 9, "saurav", 1_002), "Acme", Some(&held)).unwrap();
    assert_eq!(
        renew(
            &newer,
            "Acme",
            Some(&other),
            Some(held.registered_until_ms())
        ),
        Err(LinkRefusal::Changed)
    );
}
