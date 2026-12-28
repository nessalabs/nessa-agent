use super::*;
use crate::relay::application::OrgAdmission;
use nessa_auth_pairing::{
    adapters::org_statement::seal, adapters::pairing::NativeIdentity,
    application::pairing::PrivateKeyMaterial,
};
use nessa_auth_ports::{
    domain::org_statement::OrgStatement, domain::org_statement::MAX_REGISTRATION_LIFE_MS,
    domain::org_statement::MAX_SESSION_LIFE_MS, domain::PrincipalId,
};
use std::sync::atomic::{AtomicU64, Ordering};
use zeroize::Zeroizing;

const NOW: u64 = 1_000_000;

struct Now(AtomicU64);

impl Clock for Now {
    fn unix_milliseconds(&self) -> u64 {
        self.0.load(Ordering::SeqCst)
    }
}

fn identity(seed: u8) -> NativeIdentity {
    NativeIdentity::restore(PrivateKeyMaterial::new(Zeroizing::new([seed; 32]))).unwrap()
}

fn key_of(identity: &NativeIdentity) -> DeviceKey {
    DeviceKey::new(identity.public_key())
}

fn org() -> OrganizationId {
    OrganizationId::new("org-1").unwrap()
}

fn said(by: &NativeIdentity, life_ms: u64, body: StatementBody) -> Credential {
    let statement = OrgStatement::new(org(), key_of(by), NOW, NOW + life_ms, body).unwrap();
    Credential::new(seal(&statement, by).unwrap().into_bytes()).unwrap()
}

fn trusting(signer: &NativeIdentity) -> (Arc<Now>, OrgStatements) {
    let clock = Arc::new(Now(AtomicU64::new(NOW)));
    let relay = OrgStatements::new(org(), vec![key_of(signer)], clock.clone());
    (clock, relay)
}

#[test]
fn a_registration_admits_only_the_gateway_it_names() {
    let signer = identity(1);
    let gateway = key_of(&identity(2));
    let (_, relay) = trusting(&signer);
    let registers = |by| {
        let owner = PrincipalId::new("kai").unwrap();
        let body = StatementBody::GatewayRegistration {
            gateway_key: gateway,
            owner,
        };
        said(by, MAX_REGISTRATION_LIFE_MS, body)
    };
    let credential = registers(&signer);
    assert!(relay.registration(gateway.bytes(), &credential));
    assert!(!relay.registration(&[7; 32], &credential));
    assert!(!relay.registration(gateway.bytes(), &registers(&identity(3))));
}

#[test]
fn a_guest_session_admits_only_its_own_guest_to_its_own_gateway_in_time() {
    let signer = identity(1);
    let gateway = key_of(&identity(2));
    let guest = identity(4);
    let (clock, relay) = trusting(&signer);
    let body = StatementBody::GuestSession {
        person: PrincipalId::new("reader").unwrap(),
        guest_key: key_of(&guest),
        gateway_key: gateway,
        groups: Vec::new(),
        registry_revision: 4,
    };
    let credential = said(&signer, MAX_SESSION_LIFE_MS, body);
    let challenge = [6; 32];
    let answers = |by: &NativeIdentity| {
        by.sign_guest_relay_challenge(gateway.bytes(), &challenge)
            .unwrap()
    };
    let proof = answers(&guest);
    let strangers = answers(&identity(5));
    let admits =
        |key: &GatewayKey, challenge, proof| relay.guest(key, &credential, challenge, proof);
    assert!(admits(gateway.bytes(), &challenge, &proof));
    assert!(!admits(gateway.bytes(), &[5; 32], &proof));
    assert!(!admits(gateway.bytes(), &challenge, &strangers));
    assert!(!admits(&[7; 32], &challenge, &proof));
    clock
        .0
        .store(NOW + MAX_SESSION_LIFE_MS + 1, Ordering::SeqCst);
    assert!(!admits(gateway.bytes(), &challenge, &proof));
}
