use super::*;

fn org(id: &str) -> OrganizationId {
    OrganizationId::new(id).unwrap()
}

fn key(byte: u8) -> PublicKey {
    PublicKey::new([byte; KEY_BYTES])
}

fn session(
    signer: PublicKey,
    guest: PublicKey,
    gateway: PublicKey,
    issued: u64,
    until: u64,
    revision: u64,
) -> OrgStatement {
    OrgStatement::new(
        org("acme"),
        signer,
        issued,
        until,
        StatementBody::GuestSession {
            person: PrincipalId::new("kai").unwrap(),
            guest_key: guest,
            gateway_key: gateway,
            groups: vec![GroupId::new("gateway-team").unwrap()],
            registry_revision: revision,
        },
    )
    .unwrap()
}

const NOW: u64 = 1_000_000;

fn trust_keys() -> Vec<PublicKey> {
    vec![key(1)]
}

fn accept(
    statement: &OrgStatement,
    held: Option<&GuestSessionFacts>,
    now: u64,
) -> Result<GuestSessionFacts, StatementRefusal> {
    let organization = org("acme");
    let keys = trust_keys();
    let trust = OrgTrust {
        organization: &organization,
        keys: &keys,
    };
    accept_guest_session(statement, &trust, &key(9), &key(5), held, now)
}

#[test]
fn a_current_statement_for_this_gateway_and_key_is_accepted() {
    let facts = accept(
        &session(key(1), key(5), key(9), NOW, NOW + 60_000, 3),
        None,
        NOW,
    )
    .unwrap();
    assert_eq!(facts.person.as_str(), "kai");
    assert_eq!(facts.groups.len(), 1);
}

#[test]
fn each_check_refuses_on_its_own() {
    let cases = [
        (
            session(key(2), key(5), key(9), NOW, NOW + 60_000, 3),
            StatementRefusal::UnknownSigner,
        ),
        (
            session(key(1), key(6), key(9), NOW, NOW + 60_000, 3),
            StatementRefusal::OtherKey,
        ),
        (
            session(key(1), key(5), key(8), NOW, NOW + 60_000, 3),
            StatementRefusal::OtherGateway,
        ),
        (
            session(key(1), key(5), key(9), NOW - 120_000, NOW, 3),
            StatementRefusal::Expired,
        ),
        (
            session(
                key(1),
                key(5),
                key(9),
                NOW + CLOCK_SKEW_MS + 1,
                NOW + 120_000,
                3,
            ),
            StatementRefusal::NotYetValid,
        ),
    ];
    for (statement, refusal) in cases {
        assert_eq!(accept(&statement, None, NOW), Err(refusal));
    }
}

#[test]
fn another_organization_is_refused_even_with_a_known_key() {
    let statement = OrgStatement::new(
        org("other"),
        key(1),
        NOW,
        NOW + 60_000,
        session(key(1), key(5), key(9), NOW, NOW + 60_000, 3)
            .body()
            .clone(),
    )
    .unwrap();
    assert_eq!(
        accept(&statement, None, NOW),
        Err(StatementRefusal::OtherOrganization)
    );
}

#[test]
fn another_kind_is_refused() {
    let statement = OrgStatement::new(
        org("acme"),
        key(1),
        NOW,
        NOW + 60_000,
        StatementBody::GatewayRegistration {
            gateway_key: key(9),
            owner: PrincipalId::new("kai").unwrap(),
        },
    )
    .unwrap();
    assert_eq!(
        accept(&statement, None, NOW),
        Err(StatementRefusal::WrongKind)
    );
}

#[test]
fn only_a_newer_statement_replaces_the_held_one() {
    let held = accept(
        &session(key(1), key(5), key(9), NOW, NOW + 60_000, 3),
        None,
        NOW,
    )
    .unwrap();
    assert_eq!(
        accept(
            &session(key(1), key(5), key(9), NOW - 1, NOW + 60_000, 3),
            Some(&held),
            NOW
        ),
        Err(StatementRefusal::Older)
    );
    assert!(accept(
        &session(key(1), key(5), key(9), NOW - 1, NOW + 60_000, 4),
        Some(&held),
        NOW
    )
    .is_ok());
}

#[test]
fn a_session_statement_lives_at_most_five_minutes() {
    let refused = OrgStatement::new(
        org("acme"),
        key(1),
        NOW,
        NOW + MAX_SESSION_LIFE_MS + 1,
        session(key(1), key(5), key(9), NOW, NOW + 1, 3)
            .body()
            .clone(),
    );
    assert_eq!(refused, Err(StatementRefusal::TooLong));
}

#[test]
fn qualified_ids_carry_their_organization() {
    let id = org_qualified(&org("acme"), "kai");
    assert_eq!(id, "org:acme/kai");
    assert!(is_org_qualified(&id));
    assert_eq!(org_of_qualified(&id), Some("acme"));
    assert!(!is_org_qualified("kai"));
}
