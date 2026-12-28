use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use nessa_auth::adapters::guest_roster::GuestRoster;
use nessa_auth::application::org_link::OrgLink;
use nessa_auth::application::org_offers::MAX_OFFERS_PER_SENDER;
use nessa_auth::{
    application::group_admin::GroupClosure, application::group_admin::GroupClosureReader,
};
use nessa_auth::{application::ports::AccessError, application::ports::Clock};
use nessa_auth::{
    domain::org_statement::OrgStatement, domain::org_statement::StatementBody,
    domain::org_statement::StatementRefusal,
};
use nessa_auth::{domain::OrganizationId, domain::OwnerRef, domain::PrincipalId};
use nessa_auth_pairing::adapters::org_statement::seal;
use nessa_auth_pairing::adapters::pairing::NativeIdentity;
use nessa_auth_pairing::application::pairing::PrivateKeyMaterial;
use nessa_auth_pairing::domain::pairing::DeviceKey;
use nessa_contract_people::methods::{
    GuestsDial, GuestsGetKey, GuestsHangUp, OrganizationGetLink,
    OrganizationLink as LinkOrganization, OrganizationProveGateway, OrganizationUnlink,
};
use nessa_gateway_frame::testing::{ask, Happened, Said};
use nessa_gateway_frame::testing::{owner, person};
use nessa_gateway_frame::Caller;
use nessa_gateway_people::{
    GatewayProver, GuestVisits, LinkAndShares, LinkDecision, LinkingArea, NotLinked, OrgLinkKeeper,
    ThisGateway, VisitRefusal,
};
use serde_json::{json, Value};
use zeroize::Zeroizing;

const NOW: u64 = 1_000_000;
const LIFE: u64 = 60_000;

fn who(id: &str) -> PrincipalId {
    PrincipalId::new(id).unwrap()
}

fn org(id: &str) -> OrganizationId {
    OrganizationId::new(id).unwrap()
}

fn caller() -> Caller {
    owner(person("kai", "org-here"))
}

fn identity(seed: u8) -> NativeIdentity {
    NativeIdentity::restore(PrivateKeyMaterial::new(Zeroizing::new([seed; 32]))).unwrap()
}

fn key(seed: u8) -> DeviceKey {
    DeviceKey::new(identity(seed).public_key())
}

const SIGNER: u8 = 1;
const HERE: u8 = 9;

struct Registration {
    organization: &'static str,
    owner: &'static str,
    gateway: u8,
    issued: u64,
    signer: u8,
}

const GOOD: Registration = Registration {
    organization: "acme",
    owner: "saurav",
    gateway: HERE,
    issued: NOW,
    signer: SIGNER,
};

impl Registration {
    fn sealed(&self) -> String {
        let statement = OrgStatement::new(
            org(self.organization),
            key(self.signer),
            self.issued,
            self.issued + LIFE,
            StatementBody::GatewayRegistration {
                gateway_key: key(self.gateway),
                owner: who(self.owner),
            },
        );
        seal(&statement.unwrap(), &identity(self.signer)).unwrap()
    }

    fn params(&self) -> Value {
        json!({
            "organizationId": self.organization,
            "organizationName": "Acme",
            "keys": [key(SIGNER).hex()],
            "registration": self.sealed(),
            "relay": "wss://relay.acme.test",
        })
    }
}

struct Now;

impl Clock for Now {
    fn unix_milliseconds(&self) -> u64 {
        NOW
    }
}

struct NoGroups;

impl GroupClosureReader for NoGroups {
    fn closure(&self, _: &OrganizationId, _: &PrincipalId) -> Result<GroupClosure, AccessError> {
        Err(AccessError::Unavailable)
    }
}

#[derive(Default)]
struct Kept {
    link: Mutex<Option<OrgLink>>,
    unreadable: bool,
    loses_the_answer: bool,
    by: Mutex<Vec<(&'static str, PrincipalId, u64)>>,
}

#[async_trait]
impl OrgLinkKeeper for Kept {
    async fn current(&self) -> Result<Option<OrgLink>, AccessError> {
        if self.unreadable {
            return Err(AccessError::Unavailable);
        }
        Ok(self.link.lock().unwrap().clone())
    }

    async fn with_shares(
        &self,
        at_ms: u64,
        most: usize,
    ) -> Result<Option<LinkAndShares>, AccessError> {
        assert_eq!((at_ms, most), (NOW, MAX_OFFERS_PER_SENDER));
        Ok(self.current().await?.map(|link| LinkAndShares {
            link,
            shared_with: vec![OwnerRef::Person(who("reader"))],
            complete: false,
        }))
    }

    async fn link(
        &self,
        decide: LinkDecision<'_>,
        by: &PrincipalId,
        at_ms: u64,
    ) -> Result<OrgLink, NotLinked> {
        let mut held = self.link.lock().unwrap();
        let link = decide(held.as_ref())?;
        *held = Some(link.clone());
        self.by.lock().unwrap().push(("link", by.clone(), at_ms));
        if self.loses_the_answer {
            return Err(NotLinked::OutcomeUnknown);
        }
        Ok(link)
    }

    async fn unlink(&self, by: &PrincipalId, at_ms: u64) -> Result<usize, AccessError> {
        let held = self.link.lock().unwrap().take();
        self.by.lock().unwrap().push(("unlink", by.clone(), at_ms));
        if self.loses_the_answer {
            return Err(AccessError::Unavailable);
        }
        Ok(held.map_or(0, |_| 3))
    }
}

struct Prover(bool);

impl GatewayProver for Prover {
    fn prove(
        &self,
        organization: &OrganizationId,
        person: &PrincipalId,
        at: u64,
    ) -> Option<[u8; 64]> {
        assert_eq!(
            (organization, person, at),
            (&org("acme"), &who("saurav"), NOW)
        );
        self.0.then_some([0xab; 64])
    }
}

#[derive(Default)]
struct Visits {
    refuses: Option<VisitRefusal>,
    asked: Mutex<Vec<String>>,
    followed: Mutex<usize>,
}

impl Visits {
    fn answer<T>(&self, asked: String, answer: T) -> Result<T, VisitRefusal> {
        self.asked.lock().unwrap().push(asked);
        self.refuses.map_or(Ok(answer), Err)
    }
}

#[async_trait]
impl GuestVisits for Visits {
    async fn key(&self, caller: &PrincipalId) -> Result<DeviceKey, VisitRefusal> {
        self.answer(format!("key {}", caller.as_str()), key(5))
    }

    async fn dial(
        &self,
        caller: &PrincipalId,
        gateway: DeviceKey,
        statement: String,
    ) -> Result<String, VisitRefusal> {
        assert_eq!(gateway, key(6));
        let asked = format!("dial {} {statement}", caller.as_str());
        self.answer(asked, "/bridge/6".to_owned())
    }

    async fn hang_up(&self, caller: &PrincipalId, gateway: &DeviceKey) -> Result<(), VisitRefusal> {
        assert_eq!(gateway, &key(6));
        self.answer(format!("hang up {}", caller.as_str()), ())
    }

    async fn link_may_have_changed(&self) {
        *self.followed.lock().unwrap() += 1;
    }
}

struct World {
    kept: Arc<Kept>,
    visits: Arc<Visits>,
    area: LinkingArea,
}

fn world(kept: Kept, visits: Visits) -> World {
    let (kept, visits) = (Arc::new(kept), Arc::new(visits));
    let clock = Arc::new(Now);
    let area = LinkingArea {
        links: Some(kept.clone()),
        this_gateway: Some(ThisGateway {
            key: key(HERE),
            prover: Arc::new(Prover(true)),
            guests: Arc::new(GuestRoster::new(
                org("org-here"),
                Arc::new(NoGroups),
                clock.clone(),
            )),
        }),
        visits: Some(visits.clone()),
        clock,
    };
    World { kept, visits, area }
}

fn fresh() -> World {
    world(Kept::default(), Visits::default())
}

impl World {
    async fn link(&self, params: Value) -> Result<Value, Said> {
        ask::<LinkOrganization>(&self.area, &caller(), params).await
    }

    async fn proof(&self, organization: &str, person: &str) -> Result<Value, Said> {
        let params = json!({ "organizationId": organization, "person": person });
        ask::<OrganizationProveGateway>(&self.area, &caller(), params).await
    }

    fn followed(&self) -> usize {
        *self.visits.followed.lock().unwrap()
    }
}

fn nothing(code: &'static str) -> Result<Value, Said> {
    Err((Happened::Nothing, code, None))
}

fn unknown(code: &'static str) -> Result<Value, Said> {
    Err((Happened::Unknown, code, None))
}

fn acme() -> Value {
    json!({
        "organizationId": "acme",
        "organizationName": "Acme",
        "keys": [key(SIGNER).hex()],
        "registeredUntilMs": NOW + LIFE,
        "renewFromMs": NOW + LIFE / 2,
        "relay": "wss://relay.acme.test",
    })
}

#[tokio::test]
async fn a_gateway_links_says_so_and_unlinks() {
    let world = fresh();
    let status = || async { ask::<OrganizationGetLink>(&world.area, &caller(), json!({})).await };
    assert_eq!(
        status().await.unwrap(),
        json!({ "gatewayKey": key(HERE).hex() })
    );

    let linked = world.link(GOOD.params()).await;
    assert_eq!(linked.unwrap(), json!({ "link": acme() }));
    assert_eq!(world.followed(), 1);
    assert_eq!(
        status().await.unwrap(),
        json!({
            "gatewayKey": key(HERE).hex(),
            "link": acme(),
            "sharedWith": [{ "kind": "person", "id": "reader" }],
            "sharedWithComplete": false,
        })
    );

    let unlinked = ask::<OrganizationUnlink>(&world.area, &caller(), json!({})).await;
    assert_eq!(unlinked.unwrap(), json!({ "removedShares": 3 }));
    assert_eq!(world.followed(), 2);
    assert_eq!(
        status().await.unwrap(),
        json!({ "gatewayKey": key(HERE).hex() })
    );
    assert_eq!(
        *world.kept.by.lock().unwrap(),
        [("link", who("kai"), NOW), ("unlink", who("kai"), NOW)]
    );
}

#[tokio::test]
async fn a_link_that_does_not_fit_is_refused_and_changes_nothing() {
    let world = fresh();
    let with = |field: &str, value: Value| {
        let mut params = GOOD.params();
        params[field] = value;
        params
    };
    let refusals = [
        (with("organizationId", json!("")), "invalid_request"),
        (with("organizationName", json!(" ")), "invalid_request"),
        (with("keys", json!(["zz"])), "invalid_request"),
        (
            with("registration", json!("not sealed")),
            "statement_malformed",
        ),
        (
            with("organizationId", json!("other")),
            "statement_other_organization",
        ),
        (
            with("keys", json!([key(2).hex()])),
            "statement_unknown_signer",
        ),
        (with("renews", json!(NOW + LIFE)), "revision_moved"),
        (
            Registration { gateway: 8, ..GOOD }.params(),
            "statement_other_gateway",
        ),
        (
            Registration {
                issued: NOW - 2 * LIFE,
                ..GOOD
            }
            .params(),
            "statement_expired",
        ),
    ];
    for (params, code) in refusals {
        assert_eq!(world.link(params).await, nothing(code));
    }
    assert_eq!(world.followed(), 0);
    assert!(world.kept.link.lock().unwrap().is_none());
}

#[tokio::test]
async fn a_linked_gateway_renews_only_for_the_same_organization_and_person() {
    let world = fresh();
    world.link(GOOD.params()).await.unwrap();
    let again = world.link(GOOD.params()).await;
    assert_eq!(again, nothing("statement_older"));
    let later = Registration {
        issued: NOW + 1,
        ..GOOD
    };
    let elsewhere = Registration {
        organization: "other",
        ..later
    };
    assert_eq!(
        world.link(elsewhere.params()).await,
        nothing("organization_mismatch")
    );
    let someone = Registration {
        owner: "eve",
        ..later
    };
    assert_eq!(
        world.link(someone.params()).await,
        nothing("person_mismatch")
    );
    let mut renewal = later.params();
    renewal["renews"] = json!(NOW);
    assert_eq!(world.link(renewal.clone()).await, nothing("revision_moved"));
    renewal["renews"] = json!(NOW + LIFE);
    let renewed = world.link(renewal).await.unwrap();
    assert_eq!(renewed["link"]["registeredUntilMs"], NOW + 1 + LIFE);
}

#[tokio::test]
async fn a_lost_answer_says_the_link_may_have_changed_and_the_bridges_look() {
    let lost = Kept {
        loses_the_answer: true,
        ..Kept::default()
    };
    let world = world(lost, Visits::default());
    let linked = world.link(GOOD.params()).await;
    assert_eq!(linked, unknown("unavailable"));
    assert_eq!(world.followed(), 1);
    let unlinked = ask::<OrganizationUnlink>(&world.area, &caller(), json!({})).await;
    assert_eq!(unlinked, unknown("unavailable"));
    assert_eq!(world.followed(), 2);
}

#[tokio::test]
async fn a_proof_is_signed_only_for_the_link_this_gateway_may_hold() {
    let world = fresh();
    let proof = json!({
        "gatewayKey": key(HERE).hex(),
        "proof": "ab".repeat(64),
        "provedAtMs": NOW,
    });
    assert_eq!(world.proof("acme", "saurav").await.unwrap(), proof);
    assert_eq!(world.proof("", "saurav").await, nothing("invalid_request"));
    assert_eq!(world.proof("acme", "").await, nothing("invalid_request"));
    world.link(GOOD.params()).await.unwrap();
    assert_eq!(world.proof("acme", "saurav").await.unwrap(), proof);
    assert_eq!(
        world.proof("other", "saurav").await,
        nothing("organization_mismatch")
    );
    assert_eq!(world.proof("acme", "eve").await, nothing("person_mismatch"));
}

#[tokio::test]
async fn a_proof_that_cannot_be_made_is_refused() {
    let unreadable = Kept {
        unreadable: true,
        ..Kept::default()
    };
    let world = world(unreadable, Visits::default());
    let refused = nothing("unavailable");
    assert_eq!(world.proof("acme", "saurav").await, refused);
    let status = ask::<OrganizationGetLink>(&world.area, &caller(), json!({})).await;
    assert_eq!(status, refused);
    let mut unable = fresh();
    let here = unable.area.this_gateway.as_mut().unwrap();
    here.prover = Arc::new(Prover(false));
    assert_eq!(unable.proof("acme", "saurav").await, refused);
}

#[tokio::test]
async fn a_gateway_without_visitors_still_reads_and_drops_its_link() {
    let mut world = fresh();
    world.link(GOOD.params()).await.unwrap();
    world.area.this_gateway = None;
    world.area.visits = None;
    let status = ask::<OrganizationGetLink>(&world.area, &caller(), json!({})).await;
    let status = status.unwrap();
    assert_eq!((&status["link"], status.get("gatewayKey")), (&acme(), None));
    let refused = nothing("unavailable");
    assert_eq!(world.link(GOOD.params()).await, refused);
    assert_eq!(world.proof("acme", "saurav").await, refused);
    let unlinked = ask::<OrganizationUnlink>(&world.area, &caller(), json!({})).await;
    assert_eq!(unlinked.unwrap(), json!({ "removedShares": 3 }));
    world.area.links = None;
    let status = ask::<OrganizationGetLink>(&world.area, &caller(), json!({})).await;
    assert_eq!(status, refused);
    let unlinked = ask::<OrganizationUnlink>(&world.area, &caller(), json!({})).await;
    assert_eq!(unlinked, refused);
    let visited = ask::<GuestsGetKey>(&world.area, &caller(), json!({})).await;
    assert_eq!(visited, nothing("unavailable"));
}

fn visit() -> Value {
    json!({ "gatewayKey": key(6).hex(), "statement": "sealed" })
}

fn leave() -> Value {
    json!({ "gatewayKey": key(6).hex() })
}

#[tokio::test]
async fn a_guest_gets_a_key_dials_and_hangs_up() {
    let world = fresh();
    let guest = ask::<GuestsGetKey>(&world.area, &caller(), json!({})).await;
    assert_eq!(guest.unwrap(), json!({ "guestKey": key(5).hex() }));
    let dialed = ask::<GuestsDial>(&world.area, &caller(), visit()).await;
    assert_eq!(dialed.unwrap(), json!({ "path": "/bridge/6" }));
    let left = ask::<GuestsHangUp>(&world.area, &caller(), leave()).await;
    assert_eq!(left.unwrap(), json!({}));
    assert_eq!(
        *world.visits.asked.lock().unwrap(),
        ["key kai", "dial kai sealed", "hang up kai"]
    );
    let nowhere = json!({ "gatewayKey": "zz", "statement": "sealed" });
    let dialed = ask::<GuestsDial>(&world.area, &caller(), nowhere).await;
    assert_eq!(dialed, nothing("invalid_request"));
    let nowhere = json!({ "gatewayKey": "zz" });
    let left = ask::<GuestsHangUp>(&world.area, &caller(), nowhere).await;
    assert_eq!(left, nothing("invalid_request"));
}

#[tokio::test]
async fn a_refused_visit_says_why_and_that_nothing_happened() {
    let everywhere = [
        (VisitRefusal::NotTheLinker, "not_allowed"),
        (VisitRefusal::NotLinked, "organization_not_linked"),
        (VisitRefusal::Unavailable, "unavailable"),
    ];
    let statements = [
        (StatementRefusal::Malformed, "statement_malformed"),
        (StatementRefusal::BadSignature, "statement_bad_signature"),
        (StatementRefusal::WrongKind, "statement_wrong_kind"),
        (StatementRefusal::UnknownSigner, "statement_unknown_signer"),
        (
            StatementRefusal::OtherOrganization,
            "statement_other_organization",
        ),
        (StatementRefusal::OtherGateway, "statement_other_gateway"),
        (StatementRefusal::OtherKey, "statement_other_key"),
        (StatementRefusal::NotYetValid, "statement_not_yet_valid"),
        (StatementRefusal::Expired, "statement_expired"),
        (StatementRefusal::TooLong, "statement_too_long"),
        (StatementRefusal::Older, "statement_expired"),
    ];
    let statements = statements.map(|(refusal, code)| (VisitRefusal::Statement(refusal), code));
    let dialing = [(VisitRefusal::Capacity, "guest_limit_reached")];
    let dialing = dialing.into_iter().chain(statements);
    for (refusal, code) in everywhere.into_iter().chain(dialing) {
        let refusing = Visits {
            refuses: Some(refusal),
            ..Visits::default()
        };
        let world = world(Kept::default(), refusing);
        let dialed = ask::<GuestsDial>(&world.area, &caller(), visit()).await;
        assert_eq!(dialed, nothing(code));
        if everywhere.contains(&(refusal, code)) {
            let guest = ask::<GuestsGetKey>(&world.area, &caller(), json!({})).await;
            assert_eq!(guest, nothing(code));
            let left = ask::<GuestsHangUp>(&world.area, &caller(), leave()).await;
            assert_eq!(left, nothing(code));
        }
    }
}
