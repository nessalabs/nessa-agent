use super::*;
use crate::domain::org_statement::MAX_STATEMENT_GROUPS;
use ring::{
    rand::SystemRandom,
    signature::{Ed25519KeyPair, KeyPair},
};

struct TestSigner(Ed25519KeyPair);

impl TestSigner {
    fn new() -> Self {
        let pkcs8 = Ed25519KeyPair::generate_pkcs8(&SystemRandom::new()).unwrap();
        Self(Ed25519KeyPair::from_pkcs8(pkcs8.as_ref()).unwrap())
    }
}

impl StatementSigner for TestSigner {
    fn public_key(&self) -> DeviceKey {
        DeviceKey::new(self.0.public_key().as_ref().try_into().unwrap())
    }

    fn sign(&self, kind: StatementKind, body: &[u8]) -> Result<[u8; 64], SignerError> {
        let message = crate::adapters::pairing::org_statement_message(kind, body);
        Ok(self.0.sign(&message).as_ref().try_into().unwrap())
    }
}

fn session(signer: &TestSigner) -> OrgStatement {
    OrgStatement::new(
        OrganizationId::new("acme").unwrap(),
        signer.public_key(),
        1_000,
        61_000,
        StatementBody::GuestSession {
            person: PrincipalId::new("kai").unwrap(),
            guest_key: DeviceKey::new([5; DeviceKey::LENGTH]),
            gateway_key: DeviceKey::new([9; DeviceKey::LENGTH]),
            groups: vec![GroupId::new("platform").unwrap()],
            registry_revision: 7,
        },
    )
    .unwrap()
}

#[test]
fn a_sealed_statement_opens_to_itself() {
    let signer = TestSigner::new();
    let statement = session(&signer);
    assert_eq!(
        open(&seal(&statement, &signer).unwrap())
            .unwrap()
            .statement(),
        &statement
    );
}

#[test]
fn a_changed_byte_is_refused() {
    let signer = TestSigner::new();
    let sealed = seal(&session(&signer), &signer).unwrap();
    let (body, signature) = sealed.split_once('.').unwrap();
    let mut bytes = URL_SAFE_NO_PAD.decode(body).unwrap();
    let at = bytes.iter().position(|b| *b == b'7').unwrap();
    bytes[at] = b'8';
    let forged = format!("{}.{signature}", URL_SAFE_NO_PAD.encode(bytes));
    assert_eq!(open(&forged), Err(StatementRefusal::BadSignature));
}

#[test]
fn a_signature_by_another_key_is_refused() {
    let signer = TestSigner::new();
    let other = TestSigner::new();
    let statement = session(&signer);
    let body = serde_json::to_vec(&payload(&statement)).unwrap();
    let signature = other.sign(statement.kind(), &body).unwrap();
    let forged = format!(
        "{}.{}",
        URL_SAFE_NO_PAD.encode(&body),
        URL_SAFE_NO_PAD.encode(signature)
    );
    assert_eq!(open(&forged), Err(StatementRefusal::BadSignature));
}

#[test]
fn a_signature_under_another_kind_does_not_open() {
    let signer = TestSigner::new();
    let statement = session(&signer);
    let body = serde_json::to_vec(&payload(&statement)).unwrap();
    let signature = signer
        .sign(StatementKind::GatewayRegistration, &body)
        .unwrap();
    let forged = format!(
        "{}.{}",
        URL_SAFE_NO_PAD.encode(&body),
        URL_SAFE_NO_PAD.encode(signature)
    );
    assert_eq!(open(&forged), Err(StatementRefusal::BadSignature));
}

#[test]
fn a_signer_must_be_the_key_the_statement_names() {
    let signer = TestSigner::new();
    let other = TestSigner::new();
    assert_eq!(
        seal(&session(&signer), &other),
        Err(SignerError::Unavailable)
    );
}

#[test]
fn garbage_is_malformed() {
    for text in ["", "a", "a.b", "e30.AAAA"] {
        assert_eq!(open(text), Err(StatementRefusal::Malformed));
    }
}

fn largest_session(
    signer: &TestSigner,
    groups: Vec<GroupId>,
) -> Result<OrgStatement, StatementRefusal> {
    OrgStatement::new(
        OrganizationId::new("o".repeat(64)).unwrap(),
        signer.public_key(),
        1_000,
        61_000,
        StatementBody::GuestSession {
            person: PrincipalId::new(format!("p{}", "\"".repeat(186))).unwrap(),
            guest_key: DeviceKey::new([5; DeviceKey::LENGTH]),
            gateway_key: DeviceKey::new([9; DeviceKey::LENGTH]),
            groups,
            registry_revision: u64::MAX,
        },
    )
}

#[test]
fn the_largest_statement_the_domain_allows_seals_and_opens() {
    let signer = TestSigner::new();
    let quoted = |n: usize| GroupId::new(format!("gg{}", "\\".repeat(n))).unwrap();
    let groups: Vec<_> = (0..32).map(|_| quoted(127)).collect();
    let statement = largest_session(&signer, groups.clone()).unwrap();
    let sealed = seal(&statement, &signer).unwrap();
    assert!(sealed.len() <= MAX_STATEMENT_BYTES);
    assert_eq!(open(&sealed).unwrap().statement(), &statement);
    let mut over = groups;
    over.push(GroupId::new("g").unwrap());
    assert_eq!(
        largest_session(&signer, over),
        Err(StatementRefusal::Malformed)
    );
}

#[test]
fn many_small_groups_fit_up_to_the_count_bound() {
    let signer = TestSigner::new();
    let groups: Vec<_> = (0..MAX_STATEMENT_GROUPS)
        .map(|n| GroupId::new(format!("{n:0>31}")).unwrap())
        .collect();
    let statement = largest_session(&signer, groups.clone()).unwrap();
    assert_eq!(
        open(&seal(&statement, &signer).unwrap())
            .unwrap()
            .statement(),
        &statement
    );
    let mut over = groups;
    over.push(GroupId::new("extra").unwrap());
    assert_eq!(
        largest_session(&signer, over),
        Err(StatementRefusal::Malformed)
    );
}

fn call(signer: &TestSigner, claim: [u8; CALL_CLAIM_BYTES], life_ms: u64) -> OrgStatement {
    OrgStatement::new(
        OrganizationId::new("acme").unwrap(),
        signer.public_key(),
        1_000,
        1_000 + life_ms,
        StatementBody::EnterpriseCall { claim },
    )
    .unwrap()
}

#[test]
fn an_enterprise_call_seals_and_opens_to_its_claim() {
    let signer = TestSigner::new();
    let mut claim = [0u8; CALL_CLAIM_BYTES];
    for (index, byte) in claim.iter_mut().enumerate() {
        *byte = u8::try_from(index * 7 % 256).unwrap();
    }
    let statement = call(
        &signer,
        claim,
        crate::domain::org_statement::MAX_CALL_LIFE_MS,
    );
    let opened = open(&seal(&statement, &signer).unwrap()).unwrap();
    assert_eq!(opened.statement(), &statement);
    assert_eq!(opened.statement().kind(), StatementKind::EnterpriseCall);
}

#[test]
fn an_enterprise_call_lives_at_most_a_minute() {
    let signer = TestSigner::new();
    let over = OrgStatement::new(
        OrganizationId::new("acme").unwrap(),
        signer.public_key(),
        1_000,
        1_001 + crate::domain::org_statement::MAX_CALL_LIFE_MS,
        StatementBody::EnterpriseCall {
            claim: [1; CALL_CLAIM_BYTES],
        },
    );
    assert_eq!(over, Err(StatementRefusal::TooLong));
}

#[test]
fn an_enterprise_call_claim_must_be_lowercase_hex_of_its_width() {
    let signer = TestSigner::new();
    let statement = call(&signer, [0xab; CALL_CLAIM_BYTES], 60_000);
    let good = serde_json::to_value(payload(&statement)).unwrap();
    for bad in [
        Some("AB".repeat(CALL_CLAIM_BYTES)),
        Some("ab".repeat(CALL_CLAIM_BYTES - 1)),
        Some("ab".repeat(CALL_CLAIM_BYTES + 1)),
        Some(format!("{}zz", "ab".repeat(CALL_CLAIM_BYTES - 1))),
        None,
    ] {
        let mut changed = good.clone();
        match bad {
            Some(text) => changed["claim"] = serde_json::Value::String(text),
            None => {
                changed.as_object_mut().unwrap().remove("claim");
            }
        }
        let body = serde_json::to_vec(&changed).unwrap();
        let signature = signer.sign(StatementKind::EnterpriseCall, &body).unwrap();
        let sealed = format!(
            "{}.{}",
            URL_SAFE_NO_PAD.encode(&body),
            URL_SAFE_NO_PAD.encode(signature)
        );
        assert_eq!(open(&sealed), Err(StatementRefusal::Malformed));
    }
}
