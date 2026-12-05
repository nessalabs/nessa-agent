use super::*;
use crate::org_attest::infrastructure::SignerSeal;
use crate::relay::{application::OrgAdmission, infrastructure::OrgStatements};
use nessa_auth::{
    adapters::{offer_policy::cedar::CedarOfferPolicyEvaluator, pairing::NativeIdentity},
    application::{
        org_offers::{GuestAdmission, GuestStatementSeal, Reaching, SealedStatement},
        pairing::PrivateKeyMaterial,
        ports::PortFuture,
    },
    domain::{GroupId, OwnerRef},
};
use nessa_protocol::relay::Credential;
use std::sync::{
    atomic::{AtomicU64, Ordering},
    Mutex,
};
use zeroize::Zeroizing;

const NOW: u64 = 1_000_000;

fn org() -> OrganizationId {
    OrganizationId::new("org-1").unwrap()
}

fn who(id: &str) -> PrincipalId {
    PrincipalId::new(id).unwrap()
}

fn identity(seed: u8) -> NativeIdentity {
    NativeIdentity::restore(PrivateKeyMaterial::new(Zeroizing::new([seed; 32]))).unwrap()
}

fn key_of(identity: &NativeIdentity) -> DeviceKey {
    DeviceKey::new(identity.public_key())
}

struct Now(AtomicU64);
impl Clock for Now {
    fn unix_milliseconds(&self) -> u64 {
        self.0.load(Ordering::SeqCst)
    }
}

#[derive(Default)]
struct Offers {
    registered: Mutex<Vec<GatewayRegistration>>,
    reaching: Mutex<Vec<ShareOffer>>,
    groups: Mutex<Vec<GroupId>>,
    admitted: Mutex<Vec<GuestAdmission>>,
}

impl OrgOffers for Offers {
    fn register<'a>(
        &'a self,
        _: &'a OrganizationId,
        _: &'a PrincipalId,
        registration: GatewayRegistration,
        _: u64,
    ) -> PortFuture<'a, (), OfferRefusal> {
        self.registered.lock().unwrap().push(registration);
        Box::pin(async { Ok(()) })
    }

    fn person<'a>(
        &'a self,
        _: &'a OrganizationId,
        caller: &'a PrincipalId,
    ) -> PortFuture<'a, PrincipalId, OfferRefusal> {
        let answer = match caller.as_str() {
            "kai-phone" => Ok(who("kai")),
            "kai" | "reader" => Ok(caller.clone()),
            _ => Err(OfferRefusal::NotAMember),
        };
        Box::pin(async move { answer })
    }

    fn offer<'a>(
        &'a self,
        _: &'a OrganizationId,
        _: &'a PrincipalId,
        _: OfferRequest,
        _: u64,
        _: &'a dyn OfferPolicyEvaluator,
    ) -> PortFuture<'a, String, OfferRefusal> {
        Box::pin(async { Ok("offer-1".to_owned()) })
    }

    fn withdraw<'a>(
        &'a self,
        _: &'a OrganizationId,
        _: &'a PrincipalId,
        _: &'a str,
        _: u64,
        _: &'a dyn OfferPolicyEvaluator,
    ) -> PortFuture<'a, (), OfferRefusal> {
        Box::pin(async { Err(OfferRefusal::NotFound) })
    }

    fn reaching<'a>(
        &'a self,
        _: &'a OrganizationId,
        caller: &'a PrincipalId,
        _: u64,
        _: &'a dyn OfferPolicyEvaluator,
    ) -> PortFuture<'a, Reaching, OfferRefusal> {
        let answer = if caller.as_str() == "reader" {
            Ok(Reaching {
                revision: 4,
                person: who("reader"),
                groups: self.groups.lock().unwrap().clone(),
                offers: self.reaching.lock().unwrap().clone(),
            })
        } else {
            Err(OfferRefusal::NotAMember)
        };
        Box::pin(async move { answer })
    }

    fn sent<'a>(
        &'a self,
        _: &'a OrganizationId,
        _: &'a PrincipalId,
        _: &'a dyn OfferPolicyEvaluator,
    ) -> PortFuture<'a, Vec<ShareOffer>, OfferRefusal> {
        Box::pin(async { Ok(Vec::new()) })
    }

    fn admit_guest<'a>(
        &'a self,
        organization: &'a OrganizationId,
        caller: &'a PrincipalId,
        admission: GuestAdmission,
        now_ms: u64,
        policy: &'a dyn OfferPolicyEvaluator,
        seal: &'a dyn GuestStatementSeal,
    ) -> PortFuture<'a, SealedStatement, OfferRefusal> {
        Box::pin(async move {
            let mut found = self.reaching(organization, caller, now_ms, policy).await?;
            found
                .offers
                .retain(|offer| offer.gateway_key == admission.gateway_key);
            if found.offers.is_empty() {
                return Err(OfferRefusal::NoOffer);
            }
            let sealed = seal.seal(&found).ok_or(OfferRefusal::Unavailable)?;
            self.admitted.lock().unwrap().push(admission);
            Ok(sealed)
        })
    }
}

struct Fixture {
    org_key: Arc<NativeIdentity>,
    offers: Arc<Offers>,
    clock: Arc<Now>,
    attest: OrgAttest,
}

fn fixture() -> Fixture {
    let org_key = Arc::new(identity(1));
    let offers = Arc::new(Offers::default());
    let clock = Arc::new(Now(AtomicU64::new(NOW)));
    let attest = OrgAttest::new(
        Arc::new(SignerSeal(org_key.clone())),
        offers.clone(),
        Arc::new(CedarOfferPolicyEvaluator::new().unwrap()),
        clock.clone(),
        None,
        Some("relay.example:7443".to_owned()),
    );
    Fixture {
        org_key,
        offers,
        clock,
        attest,
    }
}

impl Fixture {
    fn relay(&self) -> OrgStatements {
        OrgStatements::new(org(), vec![key_of(&self.org_key)], self.clock.clone())
    }

    fn offer_from(&self, gateway: &DeviceKey) {
        self.offers.reaching.lock().unwrap().push(ShareOffer {
            id: "offer-1".to_owned(),
            gateway_key: *gateway,
            relay: None,
            from: who("kai"),
            subject: OwnerRef::Person(who("reader")),
            title: None,
            offered_at_ms: NOW,
        });
    }
}

fn credential(sealed: &Sealed) -> Credential {
    Credential::new(sealed.statement.as_bytes().to_vec()).unwrap()
}

#[test]
fn keys_name_the_organization_signing_key_and_relay() {
    let fixture = fixture();
    let keys = fixture.attest.keys(&org());
    assert_eq!(keys.name, "org-1");
    assert_eq!(keys.keys, vec![key_of(&fixture.org_key)]);
    assert_eq!(keys.relay.as_deref(), Some("relay.example:7443"));
}

#[tokio::test]
async fn a_gateway_is_attested_only_with_its_own_proof_for_the_callers_person() {
    let fixture = fixture();
    let gateway = identity(2);
    let key = key_of(&gateway);
    let proved = NOW - 10;
    let for_kai = gateway
        .sign_gateway_proof(&org(), &who("kai"), proved)
        .unwrap();
    let for_eve = gateway
        .sign_gateway_proof(&org(), &who("eve"), proved)
        .unwrap();
    let other = identity(3)
        .sign_gateway_proof(&org(), &who("kai"), proved)
        .unwrap();
    for (at, proof) in [(proved, for_eve), (proved, other), (proved + 1, for_kai)] {
        assert_eq!(
            fixture
                .attest
                .attest_gateway(&org(), &who("kai-phone"), key, at, &proof)
                .await,
            Err(OrgRefusal::ProofInvalid)
        );
    }
    assert_eq!(
        fixture
            .attest
            .attest_gateway(&org(), &who("eve"), key, proved, &for_kai)
            .await,
        Err(OrgRefusal::NotAMember)
    );
    assert!(fixture.offers.registered.lock().unwrap().is_empty());
    let sealed = fixture
        .attest
        .attest_gateway(&org(), &who("kai-phone"), key, proved, &for_kai)
        .await
        .unwrap();
    assert_eq!(sealed.until_ms, NOW + MAX_REGISTRATION_LIFE_MS);
    assert_eq!(
        *fixture.offers.registered.lock().unwrap(),
        vec![GatewayRegistration {
            gateway_key: key,
            owner: who("kai"),
            proved_at_ms: proved,
            issued_at_ms: NOW,
            until_ms: sealed.until_ms,
        }]
    );
    let relay = fixture.relay();
    assert!(relay.registration(key.bytes(), &credential(&sealed)));
    assert!(!relay.registration(&[7; 32], &credential(&sealed)));
}

#[tokio::test]
async fn a_guest_session_is_signed_only_where_an_offer_from_that_gateway_reaches() {
    let fixture = fixture();
    let gateway = key_of(&identity(2));
    let guest = identity(4);
    assert_eq!(
        fixture
            .attest
            .attest_session(&org(), &who("reader"), gateway, key_of(&guest))
            .await,
        Err(OrgRefusal::NoOffer)
    );
    fixture.offer_from(&gateway);
    assert_eq!(
        fixture
            .attest
            .attest_session(&org(), &who("eve"), gateway, key_of(&guest))
            .await,
        Err(OrgRefusal::NotAMember)
    );
    let sealed = fixture
        .attest
        .attest_session(&org(), &who("reader"), gateway, key_of(&guest))
        .await
        .unwrap();
    assert_eq!(sealed.until_ms, NOW + MAX_SESSION_LIFE_MS);
    assert_eq!(
        *fixture.offers.admitted.lock().unwrap(),
        vec![GuestAdmission {
            gateway_key: gateway,
            guest_key: key_of(&guest),
            until_ms: sealed.until_ms,
        }]
    );
    let relay = fixture.relay();
    let challenge = [6; 32];
    let proof = guest
        .sign_guest_relay_challenge(gateway.bytes(), &challenge)
        .unwrap();
    assert!(relay.guest(gateway.bytes(), &credential(&sealed), &challenge, &proof));
    assert!(!relay.guest(gateway.bytes(), &credential(&sealed), &[5; 32], &proof));
    let stranger = identity(5)
        .sign_guest_relay_challenge(gateway.bytes(), &challenge)
        .unwrap();
    assert!(!relay.guest(gateway.bytes(), &credential(&sealed), &challenge, &stranger));
    assert!(!relay.guest(&[7; 32], &credential(&sealed), &challenge, &proof));
    fixture.clock.0.store(sealed.until_ms + 1, Ordering::SeqCst);
    assert!(!relay.guest(gateway.bytes(), &credential(&sealed), &challenge, &proof));
}

#[tokio::test]
async fn offer_refusals_keep_their_meaning() {
    let fixture = fixture();
    assert_eq!(
        fixture
            .attest
            .withdraw(&org(), &who("kai"), "offer-9")
            .await,
        Err(OrgRefusal::OfferNotFound)
    );
    assert_eq!(
        fixture.attest.offers(&org(), &who("eve")).await,
        Err(OrgRefusal::NotAMember)
    );
}

#[tokio::test]
async fn a_guest_session_for_a_person_in_every_team_fits_a_relay_credential() {
    let fixture = fixture();
    *fixture.offers.groups.lock().unwrap() = (0..64)
        .map(|n| GroupId::new(format!("group-{n:032x}")).unwrap())
        .collect();
    let gateway = key_of(&identity(2));
    let guest = identity(4);
    fixture.offer_from(&gateway);
    let sealed = fixture
        .attest
        .attest_session(&org(), &who("reader"), gateway, key_of(&guest))
        .await
        .unwrap();
    assert!(sealed.statement.len() > 2048);
    let challenge = [6; 32];
    let proof = guest
        .sign_guest_relay_challenge(gateway.bytes(), &challenge)
        .unwrap();
    assert!(fixture
        .relay()
        .guest(gateway.bytes(), &credential(&sealed), &challenge, &proof));
}
