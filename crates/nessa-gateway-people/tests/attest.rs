use std::sync::{
    atomic::{AtomicU64, Ordering},
    Arc, Mutex,
};

use nessa_auth::{
    application::{
        org_offers::{
            GatewayRegistration, GuestAdmission, GuestStatementSeal, OfferPolicyEvaluator,
            OfferRefusal, OfferRequest, OrgOffers, Reaching, SealedStatement, ShareOffer as Offer,
        },
        ports::{Clock, PortFuture},
    },
    domain::{
        org_statement::{StatementBody, MAX_REGISTRATION_LIFE_MS, MAX_SESSION_LIFE_MS},
        GroupId, OrganizationId, OwnerRef, PrincipalId,
    },
};
use nessa_auth_adapters::offer_policy::cedar::CedarOfferPolicyEvaluator;
use nessa_auth_pairing::{
    adapters::{org_statement::open, pairing::NativeIdentity},
    application::pairing::PrivateKeyMaterial,
    domain::pairing::DeviceKey,
};
use nessa_contract_people::methods::{
    OrganizationAttestGateway, OrganizationAttestGuest, OrganizationListKeys, ShareOffersCreate,
    ShareOffersList, ShareOffersRevoke,
};
use nessa_gateway_frame::testing::{ask, Happened, Said};
use nessa_gateway_frame::testing::{owner, person};
use nessa_gateway_frame::Caller;
use nessa_gateway_people::{AttestArea, OrgAttest, SignerSeal, WhoReaches};
use nessa_protocol::relay::Credential;
use serde_json::{json, Value};
use zeroize::Zeroizing;

const NOW: u64 = 1_000_000;

fn org() -> OrganizationId {
    OrganizationId::new("org-1").unwrap()
}

fn who(id: &str) -> PrincipalId {
    PrincipalId::new(id).unwrap()
}

fn caller(id: &str) -> Caller {
    owner(person(id, "org-1"))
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
    refuses: Option<OfferRefusal>,
    registered: Mutex<Vec<GatewayRegistration>>,
    asked: Mutex<Vec<OfferRequest>>,
    withdrawn: Mutex<Vec<String>>,
    reaching: Mutex<Vec<Offer>>,
    sent: Mutex<Vec<Offer>>,
    groups: Mutex<Vec<GroupId>>,
    admitted: Mutex<Vec<GuestAdmission>>,
}

impl Offers {
    fn answer<T>(&self, answer: T) -> Result<T, OfferRefusal> {
        self.refuses.map_or(Ok(answer), Err)
    }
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
        Box::pin(async { self.answer(()) })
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
        request: OfferRequest,
        _: u64,
        _: &'a dyn OfferPolicyEvaluator,
    ) -> PortFuture<'a, String, OfferRefusal> {
        self.asked.lock().unwrap().push(request);
        Box::pin(async { self.answer("offer-1".to_owned()) })
    }

    fn withdraw<'a>(
        &'a self,
        _: &'a OrganizationId,
        _: &'a PrincipalId,
        offer: &'a str,
        _: u64,
        _: &'a dyn OfferPolicyEvaluator,
    ) -> PortFuture<'a, (), OfferRefusal> {
        self.withdrawn.lock().unwrap().push(offer.to_owned());
        Box::pin(async { self.answer(()) })
    }

    fn reaching<'a>(
        &'a self,
        _: &'a OrganizationId,
        caller: &'a PrincipalId,
        _: u64,
        _: &'a dyn OfferPolicyEvaluator,
    ) -> PortFuture<'a, Reaching, OfferRefusal> {
        let answer = if caller.as_str() == "reader" {
            self.answer(Reaching {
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
    ) -> PortFuture<'a, Vec<Offer>, OfferRefusal> {
        let sent = self.sent.lock().unwrap().clone();
        Box::pin(async move { self.answer(sent) })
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

#[derive(Default)]
struct Told(std::sync::atomic::AtomicUsize);

impl Told {
    fn times(&self) -> usize {
        self.0.load(std::sync::atomic::Ordering::SeqCst)
    }
}

impl WhoReaches for Told {
    fn may_have_changed(&self) {
        self.0.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    }
}

struct Fixture {
    org_key: Arc<NativeIdentity>,
    offers: Arc<Offers>,
    reaches: Arc<Told>,
    area: AttestArea,
}

fn fixture(offers: Offers) -> Fixture {
    let org_key = Arc::new(identity(1));
    let offers = Arc::new(offers);
    let reaches = Arc::new(Told::default());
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
        reaches: reaches.clone(),
        area: AttestArea {
            attest,
            clock,
            reaches: Some(reaches),
        },
    }
}

fn offered(id: &str, gateway: &DeviceKey) -> Offer {
    Offer {
        id: id.to_owned(),
        gateway_key: *gateway,
        relay: None,
        from: who("kai"),
        subject: OwnerRef::Person(who("reader")),
        title: None,
        offered_at_ms: NOW,
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn nothing(code: &'static str) -> Result<Value, Said> {
    Err((Happened::Nothing, code, None))
}

fn unknown(code: &'static str) -> Result<Value, Said> {
    Err((Happened::Unknown, code, None))
}

fn registration(gateway: &DeviceKey, proved: u64, proof: &[u8; 64]) -> Value {
    json!({ "gatewayKey": gateway.hex(), "provedAtMs": proved, "proof": hex(proof) })
}

fn guest_session(gateway: &DeviceKey, guest: &DeviceKey) -> Value {
    json!({ "gatewayKey": gateway.hex(), "guestKey": guest.hex() })
}

fn an_offer(gateway: &DeviceKey) -> Value {
    json!({
        "requestId": "r-1",
        "gatewayKey": gateway.hex(),
        "subject": { "kind": "person", "id": "reader" },
        "title": "Kai's Mac",
    })
}

#[tokio::test]
async fn keys_name_the_organization_signing_key_and_relay() {
    let fixture = fixture(Offers::default());
    let keys = ask::<OrganizationListKeys>(&fixture.area, &caller("kai"), json!({})).await;
    assert_eq!(
        keys.unwrap(),
        json!({
            "organizationId": "org-1",
            "organizationName": "org-1",
            "items": [key_of(&fixture.org_key).hex()],
            "relay": "relay.example:7443",
        })
    );
}

#[tokio::test]
async fn a_gateway_is_attested_only_with_its_own_proof_for_the_callers_person() {
    let fixture = fixture(Offers::default());
    let gateway = identity(2);
    let key = key_of(&gateway);
    let proved = NOW - 10;
    let proves = |by: &NativeIdentity, person: &str| {
        by.sign_gateway_proof(&org(), &who(person), proved).unwrap()
    };
    let for_kai = proves(&gateway, "kai");
    let attest = |by: &'static str, at, proof: [u8; 64]| {
        let area = &fixture.area;
        async move {
            let params = registration(&key, at, &proof);
            ask::<OrganizationAttestGateway>(area, &caller(by), params).await
        }
    };
    for (at, proof) in [
        (proved, proves(&gateway, "eve")),
        (proved, proves(&identity(3), "kai")),
        (proved + 1, for_kai),
    ] {
        let refused = attest("kai-phone", at, proof).await;
        assert_eq!(refused, nothing("gateway_proof_invalid"));
    }
    let stranger = attest("eve", proved, for_kai).await;
    assert_eq!(stranger, nothing("not_a_member"));
    assert!(fixture.offers.registered.lock().unwrap().is_empty());

    let sealed = attest("kai-phone", proved, for_kai).await.unwrap();
    let until_ms = NOW + MAX_REGISTRATION_LIFE_MS;
    assert_eq!(sealed["untilMs"], until_ms);
    assert_eq!(sealed["serverNowMs"], NOW);
    assert_eq!(
        *fixture.offers.registered.lock().unwrap(),
        [GatewayRegistration {
            gateway_key: key,
            owner: who("kai"),
            proved_at_ms: proved,
            issued_at_ms: NOW,
            until_ms,
        }]
    );
    let opened = open(sealed["statement"].as_str().unwrap()).unwrap();
    assert_eq!(opened.statement().signer(), &key_of(&fixture.org_key));
    assert_eq!(
        opened.statement().body(),
        &StatementBody::GatewayRegistration {
            gateway_key: key,
            owner: who("kai"),
        }
    );
}

#[tokio::test]
async fn a_guest_session_is_signed_only_where_an_offer_from_that_gateway_reaches() {
    let fixture = fixture(Offers::default());
    let (gateway, guest) = (key_of(&identity(2)), key_of(&identity(4)));
    let attest = |by: &'static str| {
        let area = &fixture.area;
        async move {
            let params = guest_session(&gateway, &guest);
            ask::<OrganizationAttestGuest>(area, &caller(by), params).await
        }
    };
    assert_eq!(attest("reader").await, nothing("no_offer"));
    let theirs = offered("offer-1", &gateway);
    fixture.offers.reaching.lock().unwrap().push(theirs);
    assert_eq!(attest("eve").await, nothing("not_a_member"));

    let sealed = attest("reader").await.unwrap();
    let until_ms = NOW + MAX_SESSION_LIFE_MS;
    assert_eq!(sealed["untilMs"], until_ms);
    assert_eq!(
        *fixture.offers.admitted.lock().unwrap(),
        [GuestAdmission {
            gateway_key: gateway,
            guest_key: guest,
            until_ms,
        }]
    );
    let opened = open(sealed["statement"].as_str().unwrap()).unwrap();
    assert_eq!(
        opened.statement().body(),
        &StatementBody::GuestSession {
            person: who("reader"),
            guest_key: guest,
            gateway_key: gateway,
            groups: Vec::new(),
            registry_revision: 4,
        }
    );
}

#[tokio::test]
async fn a_guest_session_for_a_person_in_every_team_fits_a_relay_credential() {
    let (gateway, guest) = (key_of(&identity(2)), key_of(&identity(4)));
    let groups = (0..64).map(|n| GroupId::new(format!("group-{n:032x}")).unwrap());
    let fixture = fixture(Offers {
        groups: Mutex::new(groups.collect()),
        reaching: Mutex::new(vec![offered("offer-1", &gateway)]),
        ..Offers::default()
    });
    let params = guest_session(&gateway, &guest);
    let sealed = ask::<OrganizationAttestGuest>(&fixture.area, &caller("reader"), params).await;
    let statement = sealed.unwrap()["statement"].as_str().unwrap().to_owned();
    assert!(statement.len() > 2048);
    assert!(Credential::new(statement.into_bytes()).is_some());
}

#[tokio::test]
async fn an_offer_is_made_listed_and_withdrawn() {
    let gateway = key_of(&identity(2));
    let fixture = fixture(Offers {
        reaching: Mutex::new(vec![offered("offer-in", &gateway)]),
        sent: Mutex::new(vec![offered("offer-out", &gateway)]),
        ..Offers::default()
    });
    let (area, reader) = (&fixture.area, caller("reader"));
    let made = ask::<ShareOffersCreate>(area, &reader, an_offer(&gateway)).await;
    assert_eq!(made.unwrap(), json!({ "offerId": "offer-1" }));
    assert_eq!(
        *fixture.offers.asked.lock().unwrap(),
        [OfferRequest {
            request_id: "r-1".to_owned(),
            gateway_key: gateway,
            relay: None,
            subject: OwnerRef::Person(who("reader")),
            title: Some("Kai's Mac".to_owned()),
        }]
    );

    let listed = |params| async move {
        let listed = ask::<ShareOffersList>(area, &caller("reader"), params).await;
        listed.unwrap()["items"].clone()
    };
    assert_eq!(
        listed(json!({})).await,
        json!([{
            "offerId": "offer-in",
            "gatewayKey": gateway.hex(),
            "from": "kai",
            "subject": { "kind": "person", "id": "reader" },
            "offeredAtMs": NOW,
        }])
    );
    let sent = listed(json!({ "sent": true })).await;
    assert_eq!(sent[0]["offerId"], "offer-out");

    let params = json!({ "offerId": "offer-out" });
    let withdrawn = ask::<ShareOffersRevoke>(area, &reader, params).await;
    assert_eq!(withdrawn.unwrap(), json!({}));
    assert_eq!(*fixture.offers.withdrawn.lock().unwrap(), ["offer-out"]);
}

#[tokio::test]
async fn each_refusal_of_the_registry_has_its_code() {
    use OfferRefusal as Of;
    let gateway = identity(2);
    let key = key_of(&gateway);
    let proof = gateway
        .sign_gateway_proof(&org(), &who("reader"), NOW)
        .unwrap();
    let refused = |refusal, method: &'static str| {
        let proof = &proof;
        async move {
            let fixture = fixture(Offers {
                refuses: Some(refusal),
                ..Offers::default()
            });
            let (area, by) = (&fixture.area, caller("reader"));
            match method {
                "attestGateway" => {
                    let params = registration(&key, NOW, proof);
                    ask::<OrganizationAttestGateway>(area, &by, params).await
                }
                "attestSession" => {
                    let params = guest_session(&key, &key);
                    ask::<OrganizationAttestGuest>(area, &by, params).await
                }
                "offer" => ask::<ShareOffersCreate>(area, &by, an_offer(&key)).await,
                "revoke" => {
                    let params = json!({ "offerId": "offer-1" });
                    ask::<ShareOffersRevoke>(area, &by, params).await
                }
                _ => ask::<ShareOffersList>(area, &by, json!({})).await,
            }
        }
    };
    for (method, refusal, code) in [
        ("attestGateway", Of::NotAMember, "not_a_member"),
        ("attestGateway", Of::StaleProof, "gateway_proof_invalid"),
        ("attestGateway", Of::Capacity, "offer_limit_reached"),
        ("attestSession", Of::NoOffer, "no_offer"),
        ("attestSession", Of::Capacity, "offer_limit_reached"),
        ("offer", Of::Invalid, "invalid_request"),
        ("offer", Of::NotAMember, "not_a_member"),
        ("offer", Of::NotRegistered, "not_registered"),
        ("offer", Of::SubjectNotFound, "subject_not_found"),
        ("offer", Of::Capacity, "offer_limit_reached"),
        ("revoke", Of::NotAMember, "not_a_member"),
        ("revoke", Of::NotFound, "offer_not_found"),
        ("revoke", Of::Capacity, "offer_limit_reached"),
        ("offers", Of::NotAMember, "not_a_member"),
        ("offers", Of::Unavailable, "unavailable"),
    ] {
        assert_eq!(refused(refusal, method).await, nothing(code), "{method}");
    }
    for method in ["attestGateway", "attestSession", "offer", "revoke"] {
        let lost = refused(Of::Unavailable, method).await;
        assert_eq!(lost, unknown("unavailable"), "{method}");
    }
}

#[tokio::test]
async fn an_ill_formed_request_reaches_nobody() {
    let fixture = fixture(Offers::default());
    let (area, by) = (&fixture.area, caller("reader"));
    let key = key_of(&identity(2));
    let refused = nothing("invalid_request");
    for (gateway, proof) in [("short", "a".repeat(128)), (&key.hex(), "a".repeat(127))] {
        let params = json!({ "gatewayKey": gateway, "provedAtMs": NOW, "proof": proof });
        assert_eq!(
            ask::<OrganizationAttestGateway>(area, &by, params).await,
            refused
        );
    }
    let params = json!({ "gatewayKey": key.hex(), "guestKey": "short" });
    assert_eq!(
        ask::<OrganizationAttestGuest>(area, &by, params).await,
        refused
    );
    let mut params = an_offer(&key);
    params["subject"]["kind"] = json!("nobody");
    assert_eq!(ask::<ShareOffersCreate>(area, &by, params).await, refused);
    assert!(fixture.offers.registered.lock().unwrap().is_empty());
    assert!(fixture.offers.asked.lock().unwrap().is_empty());
}

#[tokio::test]
async fn revoking_a_share_offer_notifies_who_reaches() {
    let fixture = fixture(Offers::default());
    assert_eq!(fixture.reaches.times(), 0);
    let revoked = ask::<ShareOffersRevoke>(
        &fixture.area,
        &caller("kai"),
        json!({ "offerId": "offer-1" }),
    )
    .await;
    assert_eq!(revoked, Ok(json!({})));
    assert_eq!(fixture.reaches.times(), 1);
}
