use super::super::tests::{bootstrap, member_issue, open_store, ready};
use crate::local::{GroupStore, SignInStore};

fn orgs(store: &SignInStore) -> OrganizationStore {
    OrganizationStore::new(Arc::clone(store.file()))
}
use super::*;
use nessa_auth::{
    application::credential_registry::CredentialRegistryFault,
    application::credential_registry::RegistryInvariant,
};
use nessa_auth::{
    application::group_admin::GroupAdmin, application::group_admin::GroupChangeRequest,
    application::group_admin::OwnerWorkStores, application::group_admin::WorkStore,
};
use nessa_auth::{domain::GroupChange, domain::GroupName};
use std::sync::Arc;

use crate::offer_policy::cedar::CedarOfferPolicyEvaluator;

const NOW: u64 = 1_000_000;
const DAY: u64 = 24 * 60 * 60 * 1000;

fn policy() -> CedarOfferPolicyEvaluator {
    CedarOfferPolicyEvaluator::new().unwrap()
}

fn org() -> OrganizationId {
    OrganizationId::new("org-1").unwrap()
}

fn who(id: &str) -> PrincipalId {
    PrincipalId::new(id).unwrap()
}

fn key(seed: u8) -> DeviceKey {
    DeviceKey::new([seed; 32])
}

fn store(directory: &tempfile::TempDir) -> SignInStore {
    let store = open_store(directory.path().join("auth/credentials.v1.json")).unwrap();
    store.bootstrap(bootstrap()).unwrap();
    for name in ["reader", "eve"] {
        let mut request = member_issue(name, &format!("{name}-credential"));
        request.principal.id = name.into();
        request.principal.kind = nessa_auth::application::dto::PrincipalKindDto::Human;
        request.principal.display_name = Some(name.into());
        request.membership.id = format!("{name}-membership");
        request.membership.principal_id = name.into();
        store.issue_sync(request).unwrap();
    }
    store
}

static PROVED: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(NOW - 60_000);

fn register(store: &SignInStore, owner: &str, gateway: u8, until: u64) {
    let proved_at_ms = PROVED.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    register_proved(store, owner, gateway, until, proved_at_ms).unwrap();
}

fn register_proved(
    store: &SignInStore,
    owner: &str,
    gateway: u8,
    until: u64,
    proved_at_ms: u64,
) -> Result<(), OfferRefusal> {
    ready(orgs(store).register(
        &org(),
        &who(owner),
        GatewayRegistration {
            gateway_key: key(gateway),
            owner: who(owner),
            proved_at_ms,
            issued_at_ms: NOW,
            until_ms: until,
        },
        NOW,
    ))
}

fn request(id: &str, gateway: u8, subject: OwnerRef) -> OfferRequest {
    OfferRequest {
        request_id: id.to_owned(),
        gateway_key: key(gateway),
        relay: Some("relay.example:7443".to_owned()),
        subject,
        title: Some("Launch plan".to_owned()),
    }
}

fn offer(
    store: &SignInStore,
    from: &str,
    request: OfferRequest,
    now: u64,
) -> Result<String, OfferRefusal> {
    ready(orgs(store).offer(&org(), &who(from), request, now, &policy()))
}

fn reaching_ids(store: &SignInStore, person: &str, now: u64) -> Vec<String> {
    ready(orgs(store).reaching(&org(), &who(person), now, &policy()))
        .unwrap()
        .offers
        .into_iter()
        .map(|offer| offer.id)
        .collect()
}

fn holding() -> OwnerWorkStores {
    let empty = || WorkStore::Open(Arc::new(Nothing));
    OwnerWorkStores {
        conversations: empty(),
        channels: empty(),
        issues: empty(),
        profiles: empty(),
        artifacts: empty(),
    }
}

struct Nothing;

impl nessa_auth::application::group_admin::GroupResources for Nothing {
    fn keeps(
        &self,
        _: &nessa_auth::domain::Owner,
    ) -> Result<Option<nessa_auth::domain::GroupRefusal>, nessa_auth::application::ports::AccessError>
    {
        Ok(None)
    }
}

fn team(store: &SignInStore, name: &str, member: Option<&str>) -> GroupId {
    let view = GroupStore::new(Arc::clone(store.file()))
        .groups_sync(&org())
        .unwrap();
    let root = view
        .groups
        .iter()
        .find(|group| group.parent.is_none())
        .unwrap()
        .id
        .clone();
    let id = GroupId::new(name).unwrap();
    let mut revision = ready(GroupStore::new(Arc::clone(store.file())).change(
        GroupChangeRequest {
            organization: org(),
            initiator: who("owner"),
            base_revision: view.revision,
            change: GroupChange::Create {
                id: id.clone(),
                parent: root,
                name: GroupName::new(name).unwrap(),
            },
            at: NOW,
        },
        &holding(),
    ))
    .unwrap()
    .revision;
    if let Some(member) = member {
        revision = ready(GroupStore::new(Arc::clone(store.file())).change(
            GroupChangeRequest {
                organization: org(),
                initiator: who("owner"),
                base_revision: revision,
                change: GroupChange::AddMember {
                    id: id.clone(),
                    membership: MembershipId::new(format!("{member}-membership")).unwrap(),
                },
                at: NOW,
            },
            &holding(),
        ))
        .unwrap()
        .revision;
    }
    let _ = revision;
    id
}

#[test]
fn an_offer_reaches_only_its_person_while_the_sender_holds_the_gateway() {
    let directory = tempfile::tempdir().unwrap();
    let store = store(&directory);
    assert_eq!(
        offer(
            &store,
            "owner",
            request("r1", 7, OwnerRef::Person(who("reader"))),
            NOW
        ),
        Err(OfferRefusal::NotRegistered)
    );
    register(&store, "owner", 7, NOW + DAY);
    let id = offer(
        &store,
        "owner",
        request("r1", 7, OwnerRef::Person(who("reader"))),
        NOW,
    )
    .unwrap();
    assert_eq!(reaching_ids(&store, "reader", NOW), vec![id.clone()]);
    assert!(reaching_ids(&store, "eve", NOW).is_empty());
    assert!(reaching_ids(&store, "reader", NOW + DAY).is_empty());
    assert_eq!(
        offer(
            &store,
            "owner",
            request("r1", 7, OwnerRef::Person(who("reader"))),
            NOW
        )
        .unwrap(),
        id
    );
    assert_eq!(
        offer(
            &store,
            "eve",
            request("e1", 7, OwnerRef::Person(who("eve"))),
            NOW
        ),
        Err(OfferRefusal::NotRegistered)
    );
}

#[test]
fn a_new_registration_takes_the_key_and_its_offers() {
    let directory = tempfile::tempdir().unwrap();
    let store = store(&directory);
    register(&store, "owner", 7, NOW + DAY);
    offer(
        &store,
        "owner",
        request("r1", 7, OwnerRef::Person(who("reader"))),
        NOW,
    )
    .unwrap();
    register(&store, "eve", 7, NOW + DAY);
    assert!(reaching_ids(&store, "reader", NOW).is_empty());
    assert_eq!(
        offer(
            &store,
            "owner",
            request("r2", 7, OwnerRef::Person(who("reader"))),
            NOW
        ),
        Err(OfferRefusal::NotRegistered)
    );
}

#[test]
fn a_team_offer_follows_membership_and_the_caller_must_be_active() {
    let directory = tempfile::tempdir().unwrap();
    let store = store(&directory);
    let design = team(&store, "design", Some("reader"));
    let empty = team(&store, "research", None);
    register(&store, "owner", 7, NOW + DAY);
    let to_design = offer(
        &store,
        "owner",
        request("t1", 7, OwnerRef::Group(design.clone())),
        NOW,
    )
    .unwrap();
    offer(
        &store,
        "owner",
        request("t2", 7, OwnerRef::Group(empty)),
        NOW,
    )
    .unwrap();
    let reach = ready(orgs(&store).reaching(&org(), &who("reader"), NOW, &policy())).unwrap();
    assert!(reach.groups.contains(&design));
    assert_eq!(reach.person, who("reader"));
    assert_eq!(
        reach
            .offers
            .iter()
            .map(|offer| offer.id.clone())
            .collect::<Vec<_>>(),
        vec![to_design]
    );
    assert!(reaching_ids(&store, "eve", NOW).is_empty());
    assert_eq!(
        offer(
            &store,
            "owner",
            request("t3", 7, OwnerRef::Group(GroupId::new("gone").unwrap())),
            NOW
        ),
        Err(OfferRefusal::SubjectNotFound)
    );
    {
        let mut slot = store.slot().unwrap();
        let mut next = slot.as_ref().unwrap().clone();
        next.memberships
            .iter_mut()
            .find(|membership| membership.id == "reader-membership")
            .unwrap()
            .state = MembershipStateDto::Disabled;
        next.revision += 1;
        store.persist(&next).unwrap();
        *slot = Some(next.clone());
        store.publish_snapshot(next).unwrap();
    }
    assert_eq!(
        ready(orgs(&store).reaching(&org(), &who("reader"), NOW, &policy())),
        Err(OfferRefusal::NotAMember)
    );
}

#[test]
fn only_the_sender_withdraws_and_offers_survive_reopen() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("auth/credentials.v1.json");
    let id = {
        let store = store(&directory);
        register(&store, "owner", 7, NOW + DAY);
        offer(
            &store,
            "owner",
            request("r1", 7, OwnerRef::Person(who("reader"))),
            NOW,
        )
        .unwrap()
    };
    let store = open_store(&path).unwrap();
    assert_eq!(reaching_ids(&store, "reader", NOW), vec![id.clone()]);
    assert_eq!(
        ready(orgs(&store).withdraw(&org(), &who("eve"), &id, NOW, &policy())),
        Err(OfferRefusal::NotFound)
    );
    ready(orgs(&store).withdraw(&org(), &who("owner"), &id, NOW, &policy())).unwrap();
    assert!(reaching_ids(&store, "reader", NOW).is_empty());
}

#[test]
fn a_sender_reads_every_offer_they_posted_and_none_of_anyone_else() {
    let directory = tempfile::tempdir().unwrap();
    let store = store(&directory);
    register(&store, "owner", 7, NOW + DAY);
    register(&store, "reader", 9, NOW + DAY);
    let kept = offer(
        &store,
        "owner",
        request("r1", 7, OwnerRef::Person(who("reader"))),
        NOW,
    )
    .unwrap();
    let gone = offer(
        &store,
        "owner",
        request("r2", 7, OwnerRef::Person(who("eve"))),
        NOW,
    )
    .unwrap();
    offer(
        &store,
        "reader",
        request("r3", 9, OwnerRef::Person(who("eve"))),
        NOW,
    )
    .unwrap();
    ready(orgs(&store).withdraw(&org(), &who("owner"), &gone, NOW, &policy())).unwrap();
    let sent = |person: &str| -> Vec<String> {
        ready(orgs(&store).sent(&org(), &who(person), &policy()))
            .unwrap()
            .into_iter()
            .map(|offer| offer.id)
            .collect()
    };
    assert_eq!(sent("owner"), vec![kept.clone()]);
    assert_eq!(sent("eve"), Vec::<String>::new());
    assert!(reaching_ids(&store, "reader", NOW + 2 * DAY).is_empty());
    assert_eq!(sent("owner"), vec![kept]);
    assert_eq!(
        ready(orgs(&store).sent(&org(), &who("stranger"), &policy())).map(|offers| offers.len()),
        Err(OfferRefusal::NotAMember)
    );
}

#[test]
fn a_lapsed_registration_is_pruned_with_its_offers_on_the_next_write() {
    let directory = tempfile::tempdir().unwrap();
    let store = store(&directory);
    register(&store, "owner", 7, NOW + DAY);
    offer(
        &store,
        "owner",
        request("r1", 7, OwnerRef::Person(who("reader"))),
        NOW,
    )
    .unwrap();
    register(&store, "owner", 8, NOW + 3 * DAY);
    offer(
        &store,
        "owner",
        request("r2", 8, OwnerRef::Person(who("reader"))),
        NOW + 2 * DAY,
    )
    .unwrap();
    let slot = store.registry().unwrap();
    let registry = slot.as_ref().unwrap();
    assert_eq!(registry.gateway_registrations.len(), 1);
    assert_eq!(registry.share_offers.len(), 1);
}

#[test]
fn a_sender_and_an_organization_hold_bounded_offers() {
    let directory = tempfile::tempdir().unwrap();
    let store = store(&directory);
    register(&store, "owner", 7, NOW + DAY);
    for n in 0..MAX_OFFERS_PER_SENDER {
        offer(
            &store,
            "owner",
            request(&format!("r{n}"), 7, OwnerRef::Person(who("reader"))),
            NOW,
        )
        .unwrap();
    }
    assert_eq!(
        offer(
            &store,
            "owner",
            request("over", 7, OwnerRef::Person(who("reader"))),
            NOW
        ),
        Err(OfferRefusal::Capacity)
    );
    let mut long = request("long", 7, OwnerRef::Person(who("reader")));
    long.title = Some("x".repeat(MAX_OFFER_TITLE + 1));
    assert_eq!(
        offer(&store, "owner", long, NOW),
        Err(OfferRefusal::Invalid)
    );
}

fn causes(store: &SignInStore) -> Vec<(&'static str, Option<String>)> {
    let slot = store.registry().unwrap();
    slot.as_ref()
        .unwrap()
        .offer_transitions
        .iter()
        .map(|transition| {
            let cause = match &transition.change {
                OfferChange::Registered { .. } => "registered",
                OfferChange::Replaced { .. } => "replaced",
                OfferChange::Offered { .. } => "offered",
                OfferChange::Withdrawn { .. } => "withdrawn",
                OfferChange::Lapsed { .. } => "lapsed",
            };
            let by = actor_of(&transition.change).map(|by| by.principal.clone());
            (cause, by)
        })
        .collect()
}

fn history(directory: &tempfile::TempDir) -> std::path::PathBuf {
    let path = directory.path().join("auth/credentials.v1.json");
    let store = store(directory);
    register(&store, "owner", 7, NOW + DAY);
    let id = offer(
        &store,
        "owner",
        request("r1", 7, OwnerRef::Person(who("reader"))),
        NOW,
    )
    .unwrap();
    ready(orgs(&store).withdraw(&org(), &who("owner"), &id, NOW, &policy())).unwrap();
    offer(
        &store,
        "owner",
        request("r2", 7, OwnerRef::Person(who("reader"))),
        NOW,
    )
    .unwrap();
    register(&store, "eve", 7, NOW + DAY);
    register(&store, "owner", 8, NOW + 3 * DAY);
    offer(
        &store,
        "owner",
        request("r3", 8, OwnerRef::Person(who("reader"))),
        NOW + 2 * DAY,
    )
    .unwrap();
    path
}

#[test]
fn every_offer_change_keeps_what_it_changed_why_and_who_did_it() {
    let directory = tempfile::tempdir().unwrap();
    let path = history(&directory);
    let store = open_store(&path).unwrap();
    let owner = Some("owner".to_owned());
    let eve = Some("eve".to_owned());
    assert_eq!(
        causes(&store),
        vec![
            ("registered", owner.clone()),
            ("offered", owner.clone()),
            ("withdrawn", owner.clone()),
            ("offered", owner.clone()),
            ("replaced", eve.clone()),
            ("replaced", eve.clone()),
            ("registered", eve.clone()),
            ("registered", owner.clone()),
            ("lapsed", None),
            ("offered", owner.clone()),
        ]
    );
}

#[test]
fn a_reopened_offer_history_with_an_impossible_change_is_refused() {
    let directory = tempfile::tempdir().unwrap();
    let path = history(&directory);
    let saved: serde_json::Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    type Tamper = fn(&mut serde_json::Value);
    let tampered: [(&str, Tamper); 9] = [
        ("a withdrawal with no offer", |value| {
            value["offerTransitions"][2]["change"]
                .as_object_mut()
                .unwrap()
                .remove("offer");
        }),
        ("a lapse with an actor", |value| {
            value["offerTransitions"][8]["change"]["by"] =
                serde_json::json!({"principal": "owner", "person": "owner"});
        }),
        (
            "a withdrawal by someone who did not send the offer",
            |value| {
                value["offerTransitions"][2]["change"]["by"]["person"] = "eve".into();
            },
        ),
        ("a registration by someone who does not own it", |value| {
            value["offerTransitions"][0]["change"]["by"]["person"] = "eve".into();
        }),
        ("an offer whose id is not its revision", |value| {
            value["offerTransitions"][1]["change"]["offer"]["id"] = "offer-999".into();
        }),
        ("an unknown actor", |value| {
            value["offerTransitions"][1]["change"]["by"]["principal"] = "stranger".into();
        }),
        (
            "a replacement with no registration that replaced it",
            |value| {
                value["offerTransitions"].as_array_mut().unwrap().remove(6);
            },
        ),
        ("a withdrawn offer that is still offered", |value| {
            let live = value["shareOffers"][0].clone();
            value["offerTransitions"][2]["change"]["offer"] = live;
        }),
        ("one offer removed twice", |value| {
            let first = value["offerTransitions"][2].clone();
            let mut again = value["offerTransitions"][4].clone();
            again["change"] = first["change"].clone();
            again["change"]["cause"] = "replaced".into();
            again["change"]["record"] = first["change"]["offer"].clone();
            again["change"]["record"]["kind"] = "offer".into();
            again["change"].as_object_mut().unwrap().remove("offer");
            again["change"]["by"] = serde_json::json!({"principal": "eve", "person": "eve"});
            value["offerTransitions"][4] = again;
        }),
    ];
    for (case, tamper) in tampered {
        let mut value = saved.clone();
        tamper(&mut value);
        std::fs::write(&path, serde_json::to_vec(&value).unwrap()).unwrap();
        assert!(
            matches!(
                open_store(&path),
                Err(LocalStoreError::InvalidRegistry {
                    fault: CredentialRegistryFault::MalformedJson { .. }
                        | CredentialRegistryFault::InvalidState(
                            RegistryInvariant::TransitionHistory
                        ),
                    ..
                })
            ),
            "{case}"
        );
    }
    std::fs::write(&path, serde_json::to_vec(&saved).unwrap()).unwrap();
    assert!(open_store(&path).is_ok());
}

#[test]
fn a_retried_offer_after_its_withdrawal_answers_the_withdrawn_offer_even_after_reopen() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("auth/credentials.v1.json");
    let id = {
        let store = store(&directory);
        register(&store, "owner", 7, NOW + DAY);
        let id = offer(
            &store,
            "owner",
            request("r1", 7, OwnerRef::Person(who("reader"))),
            NOW,
        )
        .unwrap();
        ready(orgs(&store).withdraw(&org(), &who("owner"), &id, NOW, &policy())).unwrap();
        id
    };
    let store = open_store(&path).unwrap();
    assert_eq!(
        offer(
            &store,
            "owner",
            request("r1", 7, OwnerRef::Person(who("reader"))),
            NOW
        )
        .unwrap(),
        id
    );
    assert!(reaching_ids(&store, "reader", NOW).is_empty());
    let fresh = offer(
        &store,
        "owner",
        request("r2", 7, OwnerRef::Person(who("reader"))),
        NOW,
    )
    .unwrap();
    assert_ne!(fresh, id);
    assert_eq!(reaching_ids(&store, "reader", NOW), vec![fresh]);
}

#[derive(Default)]
struct Seal {
    sealed: std::sync::Mutex<Option<Reaching>>,
    fails: bool,
}

impl GuestStatementSeal for Seal {
    fn seal(&self, reaching: &Reaching) -> Option<SealedStatement> {
        *self.sealed.lock().unwrap() = Some(reaching.clone());
        (!self.fails).then(|| SealedStatement {
            statement: "sealed".to_owned(),
            until_ms: NOW + MAX_SESSION_LIFE_MS,
        })
    }
}

fn admit_with(
    store: &SignInStore,
    seal: &Seal,
    reader: &str,
    gateway: u8,
    now: u64,
) -> Result<Reaching, OfferRefusal> {
    ready(orgs(store).admit_guest(
        &org(),
        &who(reader),
        GuestAdmission {
            gateway_key: key(gateway),
            guest_key: key(40),
            until_ms: now + MAX_SESSION_LIFE_MS,
        },
        now,
        &policy(),
        seal,
    ))
    .map(|_| seal.sealed.lock().unwrap().clone().unwrap())
}

fn admit(
    store: &SignInStore,
    reader: &str,
    gateway: u8,
    now: u64,
) -> Result<Reaching, OfferRefusal> {
    admit_with(store, &Seal::default(), reader, gateway, now)
}

fn issued(store: &SignInStore) -> Vec<(GuestDecision, String, String, Vec<String>, u64)> {
    let slot = store.registry().unwrap();
    slot.as_ref()
        .unwrap()
        .guest_admissions
        .iter()
        .map(|issuance| {
            (
                issuance.decision,
                issuance.by.principal.clone(),
                issuance.gateway_key.clone(),
                issuance.offer_ids.clone(),
                issuance.until_ms,
            )
        })
        .collect()
}

#[test]
fn every_guest_session_decision_is_kept_as_evidence_in_the_save_that_makes_it() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("auth/credentials.v1.json");
    {
        let store = store(&directory);
        register(&store, "owner", 7, NOW + DAY);
        assert_eq!(admit(&store, "reader", 7, NOW), Err(OfferRefusal::NoOffer));
        let id = offer(
            &store,
            "owner",
            request("r1", 7, OwnerRef::Person(who("reader"))),
            NOW,
        )
        .unwrap();
        assert_eq!(admit(&store, "eve", 7, NOW), Err(OfferRefusal::NoOffer));
        assert_eq!(admit(&store, "reader", 8, NOW), Err(OfferRefusal::NoOffer));
        assert_eq!(
            ready(orgs(&store).admit_guest(
                &org(),
                &who("reader"),
                GuestAdmission {
                    gateway_key: key(7),
                    guest_key: key(40),
                    until_ms: NOW + MAX_SESSION_LIFE_MS + 1,
                },
                NOW,
                &policy(),
                &Seal::default(),
            )),
            Err(OfferRefusal::Invalid)
        );
        let reaching = admit(&store, "reader", 7, NOW).unwrap();
        assert_eq!(
            reaching
                .offers
                .iter()
                .map(|offer| offer.id.clone())
                .collect::<Vec<_>>(),
            vec![id.clone()]
        );
        let slot = store.registry().unwrap();
        assert_eq!(reaching.revision, slot.as_ref().unwrap().revision);
    }
    let store = open_store(&path).unwrap();
    let kept = issued(&store);
    assert_eq!(
        kept.iter()
            .map(|(decision, by, gateway, _, _)| (*decision, by.as_str(), gateway.clone()))
            .collect::<Vec<_>>(),
        vec![
            (GuestDecision::NoOffer, "reader", key(7).hex()),
            (GuestDecision::NoOffer, "eve", key(7).hex()),
            (GuestDecision::NoOffer, "reader", key(8).hex()),
            (GuestDecision::Issued, "reader", key(7).hex()),
        ]
    );
    assert!(kept[..3].iter().all(|(_, _, _, ids, _)| ids.is_empty()));
    assert_eq!(kept[3].4, NOW + MAX_SESSION_LIFE_MS);
    drop(store);
    let saved: serde_json::Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    type Tamper = fn(&mut serde_json::Value);
    let tampered: [(&str, Tamper); 9] = [
        ("a refusal naming offers", |value| {
            let ids = value["guestAdmissions"][3]["offerIds"].clone();
            value["guestAdmissions"][0]["offerIds"] = ids;
        }),
        ("an issue turned into a refusal", |value| {
            value["guestAdmissions"][3]["decision"] = "noOffer".into();
        }),
        ("another gateway than its offer's", |value| {
            value["guestAdmissions"][3]["gatewayKey"] = key(9).hex().into();
        }),
        ("an offer made after it", |value| {
            value["guestAdmissions"][3]["offerIds"] = serde_json::json!(["offer-999"]);
        }),
        ("one offer twice", |value| {
            let id = value["guestAdmissions"][3]["offerIds"][0].clone();
            value["guestAdmissions"][3]["offerIds"] = serde_json::json!([id.clone(), id]);
        }),
        ("an unknown reader", |value| {
            value["guestAdmissions"][3]["by"]["principal"] = "stranger".into();
        }),
        ("a session longer than five minutes", |value| {
            value["guestAdmissions"][3]["untilMs"] = (NOW + MAX_SESSION_LIFE_MS + 1).into();
        }),
        ("no offer behind it", |value| {
            value["guestAdmissions"][3]["offerIds"] = serde_json::json!([]);
        }),
        ("a key that is not a key", |value| {
            value["guestAdmissions"][3]["guestKey"] = "zz".into();
        }),
    ];
    for (case, tamper) in tampered {
        let mut value = saved.clone();
        tamper(&mut value);
        std::fs::write(&path, serde_json::to_vec(&value).unwrap()).unwrap();
        assert!(
            matches!(
                open_store(&path),
                Err(LocalStoreError::InvalidRegistry {
                    fault: CredentialRegistryFault::InvalidState(
                        RegistryInvariant::TransitionHistory
                    ),
                    ..
                })
            ),
            "{case}"
        );
    }
    std::fs::write(&path, serde_json::to_vec(&saved).unwrap()).unwrap();
    assert!(open_store(&path).is_ok());
}

#[test]
fn a_registration_needs_a_fresh_proof_newer_than_the_one_it_replaces() {
    let directory = tempfile::tempdir().unwrap();
    let store = store(&directory);
    let old = NOW - MAX_GATEWAY_PROOF_AGE_MS - 1;
    assert_eq!(
        register_proved(&store, "owner", 7, NOW + DAY, old),
        Err(OfferRefusal::StaleProof)
    );
    assert_eq!(
        register_proved(&store, "owner", 7, NOW + DAY, NOW + CLOCK_SKEW_MS + 1),
        Err(OfferRefusal::StaleProof)
    );
    register_proved(&store, "owner", 7, NOW + DAY, NOW - 10).unwrap();
    register_proved(&store, "owner", 7, NOW + DAY, NOW - 10).unwrap();
    register_proved(&store, "eve", 7, NOW + DAY, NOW - 5).unwrap();
    assert_eq!(
        register_proved(&store, "owner", 7, NOW + DAY, NOW - 10),
        Err(OfferRefusal::StaleProof)
    );
    assert_eq!(
        register_proved(&store, "owner", 7, NOW + DAY, NOW - 5),
        Err(OfferRefusal::StaleProof)
    );
    register_proved(&store, "owner", 7, NOW + DAY, NOW - 4).unwrap();
}

#[test]
fn an_admission_whose_statement_cannot_be_sealed_keeps_no_issued_evidence() {
    let directory = tempfile::tempdir().unwrap();
    let store = store(&directory);
    register(&store, "owner", 7, NOW + DAY);
    offer(
        &store,
        "owner",
        request("r1", 7, OwnerRef::Person(who("reader"))),
        NOW,
    )
    .unwrap();
    let failing = Seal {
        fails: true,
        ..Seal::default()
    };
    assert_eq!(
        admit_with(&store, &failing, "reader", 7, NOW),
        Err(OfferRefusal::Unavailable)
    );
    assert!(issued(&store).is_empty());
    admit(&store, "reader", 7, NOW).unwrap();
    assert_eq!(
        issued(&store)
            .iter()
            .map(|(decision, ..)| *decision)
            .collect::<Vec<_>>(),
        vec![GuestDecision::Issued]
    );
}
