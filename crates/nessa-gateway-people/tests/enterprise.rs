#[path = "support/world.rs"]
mod world;

use nessa_auth::application::org_publication::RuleChangeError;
use nessa_auth::application::ports::AccessError;
use nessa_auth::domain::{MembershipRole, PersonName};
use nessa_contract_people::methods::{
    EnterpriseCreateInvite, EnterpriseGet, EnterpriseGetInvite, EnterpriseGetWaitingInvite,
    EnterpriseJoin, EnterpriseLeave, EnterpriseListAdmins, EnterpriseListInvites,
    EnterpriseListPeople, EnterprisePrepareChange, EnterpriseRemoveOrganization,
    EnterpriseRemovePerson, EnterpriseRenamePerson, EnterpriseRenewLink, EnterpriseRestorePerson,
    EnterpriseRevokeInvite, EnterpriseSetAdmins, EnterpriseSetIdentity, EnterpriseSetPolicy,
    EnterpriseSuspendPerson,
};
use nessa_enterprise::application::{
    AdminChange, AdminPeopleAnswer, AdminPeoplePage, AdminPerson, AdminRelayAnswer, ApplyAnswer,
    JoinAnswer,
};
use nessa_enterprise::domain::{
    Directory, EnterpriseId, Membership, OrgEntry, OrgName, Refusal, Revision, Standing,
};
use nessa_gateway_frame::testing::SignedIn;
use nessa_gateway_frame::testing::{ask, Happened, Said};
use nessa_gateway_frame::Handle;
use nessa_gateway_people::{EnterpriseArea, WaitingInvite};
use nessa_product_values::Method;
use nessa_protocol::protocol::LISTED_ROOM_BYTES;
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};
use world::{caller, person, token, view, World, EXPIRED_TOKEN, GOOD_TOKEN, NOW_MS};

fn of_one() -> World {
    World::holding(Some(view(true, 2)))
}

fn nothing<T>(code: &'static str) -> Result<T, Said> {
    Err((Happened::Nothing, code, None))
}

fn unknown<T>(code: &'static str) -> Result<T, Said> {
    Err((Happened::Unknown, code, None))
}

fn refused<T>(refusal: Refusal) -> Result<T, Said> {
    let details = json!({ "refusal": refusal.as_str() });
    Err((Happened::Nothing, "enterprise_refused", Some(details)))
}

async fn says<M: Method>(world: World, params: Value) -> Result<Value, Said>
where
    EnterpriseArea: Handle<M>,
{
    ask::<M>(&world.area(), &caller(), params).await
}

#[test]
fn every_enterprise_and_directory_method_has_its_handler() {
    let routes = of_one().area().routes();
    for name in nessa_contract_people::methods::names::ALL {
        let ours = name.starts_with("enterprise.");
        let shared = [
            "folderGrants.set",
            "folderGrants.revoke",
            "folderGrants.list",
        ];
        assert_eq!(
            routes.answers(name),
            ours && !shared.contains(name),
            "{name}"
        );
    }
}

#[tokio::test]
async fn status_says_the_role_the_enterprise_gives_the_caller() {
    let one = says::<EnterpriseGet>(of_one(), json!({})).await;
    let one = one.unwrap();
    assert_eq!(one["role"], "admin");
    assert_eq!(one["organizations"][0]["yours"], true);
    assert_eq!(one["complete"], true);
    let mut world = of_one();
    world.access = SignedIn::now(person(5).as_str(), "o1", MembershipRole::Member);
    let member = says::<EnterpriseGet>(world, json!({})).await.unwrap();
    assert_eq!(member["role"], "member");
    let mut served = World::served();
    served.access = SignedIn::now(person(5).as_str(), "o1", MembershipRole::Member);
    let served = says::<EnterpriseGet>(served, json!({})).await.unwrap();
    assert_eq!(served["role"], "admin");
    let mut parts = view(false, 2);
    parts.admins = [person(6)].into();
    let member = says::<EnterpriseGet>(World::holding(Some(parts)), json!({})).await;
    assert_eq!(member.unwrap()["role"], "member");
    let mut parts = view(false, 2);
    parts.people.remove(0);
    let unlisted = says::<EnterpriseGet>(World::holding(Some(parts)), json!({})).await;
    assert_eq!(unlisted.unwrap()["role"], Value::Null);
}

#[tokio::test]
async fn every_member_reads_the_admins_and_a_hidden_one_has_no_name() {
    let mut parts = view(false, 2);
    parts.admins = [person(1), person(5), person(6)].into();
    parts.memberships.insert(Membership {
        person: person(6),
        organization: world::org("o2"),
    });
    parts.people.reverse();
    let mut world = World::holding(Some(parts));
    world.access = SignedIn::now(person(5).as_str(), "o1", MembershipRole::Member);
    let listed = says::<EnterpriseListAdmins>(world, json!({})).await;
    let own = json!({ "organization": "o1", "name": "o1" });
    assert_eq!(
        listed,
        Ok(json!({
            "items": [
                { "person": person(5).as_str(), "name": "Ada", "organization": own },
                { "person": person(6).as_str(), "name": "Grace", "organization": own },
                { "person": person(1).as_str(), "name": null, "organization": null },
            ],
            "complete": true,
        }))
    );
    let empty = says::<EnterpriseListAdmins>(World::holding(None), json!({})).await;
    assert_eq!(empty, nothing("unavailable"));
}

#[tokio::test]
async fn an_admin_in_a_hidden_organization_is_not_placed_in_it() {
    let mut parts = view(false, 2);
    parts.admins = [person(6)].into();
    parts.memberships = [(5, "o1"), (6, "o2")]
        .map(|(seed, organization)| Membership {
            person: person(seed),
            organization: world::org(organization),
        })
        .into();
    parts.orgs[1].effective_policy.directory = Directory::Hidden;
    let listed = says::<EnterpriseListAdmins>(World::holding(Some(parts)), json!({})).await;
    let listed = listed.unwrap();
    assert_eq!(listed["items"][0]["name"], "Grace");
    assert_eq!(listed["items"][0]["organization"], Value::Null);
}

#[tokio::test]
async fn a_status_too_long_for_one_answer_is_cut_and_says_so() {
    let mut parts = view(false, 2);
    let own = parts.orgs[0].clone();
    parts.orgs.extend((0..999).map(|index| OrgEntry {
        organization: world::org(&format!("{index:0>200}")),
        name: OrgName::new("n".repeat(64)).unwrap(),
        ..own.clone()
    }));
    let cut = says::<EnterpriseGet>(World::holding(Some(parts)), json!({})).await;
    let cut = cut.unwrap();
    assert_eq!(cut["complete"], false);
    assert_eq!(cut["organizations"][0]["organizationId"], "o1");
    let kept = cut["organizations"].as_array().unwrap().len();
    assert!((100..1_000).contains(&kept), "{kept}");
    let sent = cut.to_string().len();
    assert!(sent <= LISTED_ROOM_BYTES, "{sent}");
}

#[tokio::test]
async fn status_is_refused_without_a_current_sign_in_or_a_view() {
    let mut world = of_one();
    world.access = SignedIn::unreadable(AccessError::Unavailable);
    let away = says::<EnterpriseGet>(world, json!({})).await;
    assert_eq!(away, nothing("unavailable"));
    let mut world = of_one();
    world.access = SignedIn::unreadable(AccessError::InvalidCredential);
    let gone = says::<EnterpriseGet>(world, json!({})).await;
    assert_eq!(gone, nothing("not_allowed"));
    let empty = says::<EnterpriseGet>(World::holding(None), json!({})).await;
    assert_eq!(empty, nothing("unavailable"));
}

#[tokio::test]
async fn an_invite_is_shown_before_it_is_accepted() {
    let shown = says::<EnterpriseGetInvite>(of_one(), json!({ "token": GOOD_TOKEN }));
    let shown = shown.await.unwrap();
    assert_eq!(shown["enterpriseName"], "Acme");
    assert_eq!(shown["organizationName"], "Beta");
    let bad = says::<EnterpriseGetInvite>(of_one(), json!({ "token": "bad" }));
    assert_eq!(bad.await, nothing("invite_token_invalid"));
}

struct Kept(&'static str, Mutex<Vec<String>>);

#[async_trait::async_trait]
impl WaitingInvite for Kept {
    async fn token(&self) -> Option<String> {
        Some(self.0.to_owned())
    }

    async fn used(&self, token: &str) {
        self.1.lock().unwrap().push(token.to_owned());
    }
}

#[tokio::test]
async fn spec_entorg_035_a_waiting_invite_is_only_for_an_admin_who_can_still_use_it() {
    async fn waits(world: World, kept: Option<&'static str>) -> Result<Value, Said> {
        let mut area = world.area();
        area.waiting =
            kept.map(|token| Arc::new(Kept(token, Mutex::default())) as Arc<dyn WaitingInvite>);
        ask::<EnterpriseGetWaitingInvite>(&area, &caller(), json!({})).await
    }
    let none = Ok(json!({ "token": null }));
    let given = waits(of_one(), Some(GOOD_TOKEN)).await;
    assert_eq!(given, Ok(json!({ "token": GOOD_TOKEN })));
    assert_eq!(waits(of_one(), None).await, none);
    assert_eq!(waits(of_one(), Some("bad")).await, none);
    let mut joined = World::served();
    joined.access = SignedIn::now(person(5).as_str(), "o1", MembershipRole::Admin);
    assert_eq!(waits(joined, Some(GOOD_TOKEN)).await, none);
    assert_eq!(waits(of_one(), Some(EXPIRED_TOKEN)).await, none);
    let mut member = of_one();
    member.access = SignedIn::now(person(5).as_str(), "o1", MembershipRole::Member);
    let refused = waits(member, Some(GOOD_TOKEN)).await;
    assert_eq!(refused, nothing("not_allowed"));
}

#[tokio::test]
async fn spec_entorg_035_a_waiting_invite_is_put_away_once_it_is_used() {
    async fn told_used(joins: JoinAnswer) -> Vec<String> {
        let kept = Arc::new(Kept(GOOD_TOKEN, Mutex::default()));
        let mut area = World { joins, ..of_one() }.area();
        area.waiting = Some(kept.clone());
        let params = json!({ "token": GOOD_TOKEN });
        let _ = ask::<EnterpriseJoin>(&area, &caller(), params).await;
        let used = kept.1.lock().unwrap().clone();
        used
    }
    let joined = JoinAnswer::Joined {
        enterprise: EnterpriseId::new("ent-e").unwrap(),
        revision: Revision::new(9).unwrap(),
    };
    assert_eq!(told_used(joined).await, [GOOD_TOKEN]);
    let spent = JoinAnswer::Refused(Refusal::InviteSpent);
    assert_eq!(told_used(spent).await, [GOOD_TOKEN]);
    let stale = JoinAnswer::Refused(Refusal::AcceptanceStale);
    assert!(told_used(stale).await.is_empty());
    assert!(told_used(JoinAnswer::Unreachable).await.is_empty());
}

#[tokio::test]
async fn joining_says_whether_it_may_have_happened() {
    let with = |joins| World { joins, ..of_one() };
    let good = || json!({ "token": GOOD_TOKEN });
    let joined = JoinAnswer::Joined {
        enterprise: EnterpriseId::new("ent-e").unwrap(),
        revision: Revision::new(9).unwrap(),
    };
    let joined = says::<EnterpriseJoin>(with(joined), good()).await;
    assert_eq!(
        joined,
        Ok(json!({ "state": "joined", "enterprise": "ent-e", "revision": 9 }))
    );
    let bad = says::<EnterpriseJoin>(of_one(), json!({ "token": "bad" })).await;
    assert_eq!(bad, nothing("invite_token_invalid"));
    let spent = with(JoinAnswer::Refused(Refusal::InviteSpent));
    let spent = says::<EnterpriseJoin>(spent, good()).await;
    assert_eq!(spent, refused(Refusal::InviteSpent));
    let lost = says::<EnterpriseJoin>(with(JoinAnswer::Unreachable), good()).await;
    assert_eq!(lost, unknown("unavailable"));
}

#[tokio::test]
async fn repinning_needs_a_good_token_and_an_answer() {
    let mut world = World::served();
    world.next = Some(view(false, 3));
    let done = says::<EnterpriseRenewLink>(world, json!({ "token": GOOD_TOKEN })).await;
    assert_eq!(done, Ok(json!({ "revision": 3 })));
    let bad = says::<EnterpriseRenewLink>(World::served(), json!({ "token": "bad" })).await;
    assert_eq!(bad, nothing("invite_token_invalid"));
    let lost = says::<EnterpriseRenewLink>(World::served(), json!({ "token": GOOD_TOKEN })).await;
    assert_eq!(lost, unknown("unavailable"));
}

#[tokio::test(start_paused = true)]
async fn leaving_says_what_came_of_it() {
    let with = |applies| World {
        applies,
        ..World::served()
    };
    let last = with(ApplyAnswer::Refused(Refusal::LastEnterpriseAdmin));
    let last = says::<EnterpriseLeave>(last, json!({})).await;
    assert_eq!(last, refused(Refusal::LastEnterpriseAdmin));
    let one = with(ApplyAnswer::Refused(Refusal::EnterpriseOfOne));
    let one = says::<EnterpriseLeave>(one, json!({})).await;
    assert_eq!(one, nothing("enterprise_of_one"));
    let lost = says::<EnterpriseLeave>(with(ApplyAnswer::Unreachable), json!({})).await;
    assert_eq!(lost, unknown("unavailable"));
    let mut world = World::served();
    world.registry.leaves = Err(RuleChangeError::NotMember);
    let stranger = says::<EnterpriseLeave>(world, json!({})).await;
    assert_eq!(stranger, nothing("not_allowed"));
    let mut world = World::served();
    world.registry.leaves = Err(RuleChangeError::Unavailable);
    let unrecorded = says::<EnterpriseLeave>(world, json!({})).await;
    assert_eq!(unrecorded, unknown("unavailable"));
}

#[tokio::test]
async fn invites_are_listed_for_an_admin_only() {
    for world in [of_one(), World::served()] {
        let listed = says::<EnterpriseListInvites>(world, json!({}))
            .await
            .unwrap();
        assert_eq!(listed["items"][0]["organizationName"], "Beta");
        assert_eq!(listed["items"][0]["issuedBy"]["name"], "Ada");
        assert_eq!(listed["complete"], true);
    }
    let mut world = of_one();
    world.access = SignedIn::now(person(5).as_str(), "o1", MembershipRole::Member);
    let member = says::<EnterpriseListInvites>(world, json!({})).await;
    assert_eq!(member, nothing("not_allowed"));
    let mut parts = view(false, 2);
    parts.admins = [person(6)].into();
    let other = says::<EnterpriseListInvites>(World::holding(Some(parts)), json!({})).await;
    assert_eq!(other, nothing("not_allowed"));
    let empty = says::<EnterpriseListInvites>(World::holding(None), json!({})).await;
    assert_eq!(empty, nothing("unavailable"));
}

type Changes = Vec<(&'static str, Value, AdminChange)>;

fn changes() -> Changes {
    let who = person(6).as_str().to_owned();
    let person = person(6);
    vec![
        (
            "enterprise.createInvite",
            json!({ "organizationName": "Beta", "expiresAtMs": 9 }),
            AdminChange::Invite {
                organization_name: OrgName::new("Beta").unwrap(),
                expires_at_ms: nessa_enterprise::domain::Milliseconds::new(9).unwrap(),
            },
        ),
        (
            "enterprise.revokeInvite",
            json!({ "invite": token().invite_ref().as_str() }),
            AdminChange::WithdrawInvite {
                invite: token().invite_ref(),
            },
        ),
        (
            "enterprise.removeOrganization",
            json!({ "organization": "o2" }),
            AdminChange::RemoveOrg {
                organization: world::org("o2"),
            },
        ),
        (
            "enterprise.setPolicy",
            json!({ "policy": { "directory": "listed", "sharingOut": true, "sharingIn": true } }),
            AdminChange::SetPolicy {
                policy: nessa_enterprise::domain::OrgPolicy::OPEN,
            },
        ),
        (
            "enterprise.setIdentity",
            json!({ "identity": {
                "issuer": "https://sign-in.example",
                "client": "nessa",
                "membership": "token_claim",
            } }),
            AdminChange::SetIdentity {
                identity: view(true, 2).identity,
            },
        ),
        (
            "enterprise.setAdmins",
            json!({ "admins": [who] }),
            AdminChange::SetAdmins {
                admins: nessa_enterprise::domain::AdminSet::new([person.clone()].into()).unwrap(),
            },
        ),
        (
            "enterprise.renamePerson",
            json!({ "person": who, "displayName": "Lin" }),
            AdminChange::Rename {
                person: person.clone(),
                display_name: PersonName::new("Lin").unwrap(),
            },
        ),
        (
            "enterprise.suspendPerson",
            json!({ "person": who }),
            AdminChange::Suspend {
                person: person.clone(),
            },
        ),
        (
            "enterprise.removePerson",
            json!({ "person": who }),
            AdminChange::Remove {
                person: person.clone(),
            },
        ),
        (
            "enterprise.restorePerson",
            json!({ "person": who }),
            AdminChange::Restore { person },
        ),
    ]
}

async fn change(area: &EnterpriseArea, method: &str, params: Value) -> Result<Value, Said> {
    macro_rules! by_name {
        ($($method:ident)*) => {
            $(if method == $method::NAME {
                return ask::<$method>(area, &caller(), params).await;
            })*
        };
    }
    by_name! {
        EnterpriseCreateInvite EnterpriseRevokeInvite EnterpriseRemoveOrganization EnterpriseSetPolicy
        EnterpriseSetIdentity EnterpriseSetAdmins EnterpriseRenamePerson EnterpriseSuspendPerson
        EnterpriseRemovePerson EnterpriseRestorePerson
    }
    unreachable!("{method} is not an admin's change")
}

fn with(params: &Value, more: Value) -> Value {
    let mut all = params.as_object().unwrap().clone();
    all.extend(more.as_object().unwrap().clone());
    Value::Object(all)
}

#[tokio::test]
async fn each_change_reaches_the_authority_as_it_was_asked() {
    for (method, params, asked) in changes() {
        let mut world = of_one();
        world.relays = match method {
            "enterprise.createInvite" => AdminRelayAnswer::Invited {
                revision: Revision::new(3).unwrap(),
                invite: token().invite_ref(),
                token: Box::new(token()),
            },
            _ => AdminRelayAnswer::Committed(Revision::new(3).unwrap()),
        };
        let (area, relay) = world.linked();
        let given = with(&params, json!({ "ifRevision": 2 }));
        let answer = change(&area, method, given).await.unwrap();
        assert_eq!(answer["revision"], 3, "{method}");
        if method == "enterprise.createInvite" {
            assert_eq!(answer["token"], GOOD_TOKEN);
            assert_eq!(answer["expiresAtMs"], NOW_MS * 2);
        }
        let reached = relay.asked.lock().unwrap().clone();
        assert_eq!(
            reached,
            [(person(5).as_str().to_owned(), 2, asked)],
            "{method}"
        );
    }
}

#[tokio::test]
async fn in_a_served_enterprise_a_change_needs_a_fresh_sign_in() {
    for (method, params, _) in changes() {
        let given = with(&params, json!({ "ifRevision": 2 }));
        let (area, relay) = World::served().linked();
        let bare = change(&area, method, given.clone()).await;
        assert_eq!(bare, nothing("enterprise_sign_in_required"), "{method}");
        assert!(relay.asked.lock().unwrap().is_empty());
        let given = with(&given, json!({ "idToken": "fresh" }));
        let _ = change(&area, method, given).await;
        assert_eq!(relay.asked.lock().unwrap()[0].0, "token fresh", "{method}");
    }
}

#[tokio::test]
async fn each_answer_of_the_authority_has_its_refusal() {
    for (method, params, _) in changes() {
        let given = with(&params, json!({ "ifRevision": 2 }));
        let answers = |relays| World { relays, ..of_one() };
        let area = answers(AdminRelayAnswer::Refused(Refusal::NotPermitted)).area();
        let not_permitted = change(&area, method, given.clone()).await;
        assert_eq!(not_permitted, refused(Refusal::NotPermitted), "{method}");
        let area = answers(AdminRelayAnswer::SessionInvalid).area();
        let signed_out = change(&area, method, given.clone()).await;
        assert_eq!(
            signed_out,
            nothing("enterprise_sign_in_required"),
            "{method}"
        );
        let area = answers(AdminRelayAnswer::Unavailable).area();
        let lost = change(&area, method, given.clone()).await;
        assert_eq!(lost, unknown("unavailable"), "{method}");
        let mut world = answers(AdminRelayAnswer::Conflict);
        world.next = Some(view(true, 7));
        let moved = change(&world.area(), method, given).await;
        let details = Some(json!({ "revision": 7 }));
        assert_eq!(
            moved,
            Err((Happened::Nothing, "revision_moved", details)),
            "{method} says the revision there is now, not the one held before"
        );
        for asked in [1, 2] {
            let given = with(&params, json!({ "ifRevision": asked }));
            let area = answers(AdminRelayAnswer::Conflict).area();
            let not_known = change(&area, method, given).await;
            assert_eq!(
                not_known,
                nothing("unavailable"),
                "{method} offers no revision it did not just read"
            );
        }
    }
}

#[tokio::test]
async fn an_ill_formed_change_reaches_nobody() {
    let (area, relay) = of_one().linked();
    let bad = [
        (
            "enterprise.createInvite",
            json!({ "organizationName": "", "expiresAtMs": 9 }),
        ),
        ("enterprise.revokeInvite", json!({ "invite": "" })),
        (
            "enterprise.removeOrganization",
            json!({ "organization": "" }),
        ),
        ("enterprise.setAdmins", json!({ "admins": ["nobody"] })),
        (
            "enterprise.renamePerson",
            json!({ "person": person(6).as_str(), "displayName": "" }),
        ),
        ("enterprise.suspendPerson", json!({ "person": "nobody" })),
        ("enterprise.removePerson", json!({ "person": "nobody" })),
        ("enterprise.restorePerson", json!({ "person": "nobody" })),
    ];
    for (method, params) in bad {
        let given = with(&params, json!({ "ifRevision": 2 }));
        let answer = change(&area, method, given).await;
        assert_eq!(answer, nothing("invalid_request"), "{method}");
    }
    assert!(relay.asked.lock().unwrap().is_empty());
}

#[tokio::test]
async fn a_change_is_prepared_only_from_the_params_of_its_method() {
    let prepare = |world: World, method: &'static str, params: Value| async move {
        let given = json!({ "method": method, "params": params });
        says::<EnterprisePrepareChange>(world, given).await
    };
    for (method, params, _) in changes() {
        let one = prepare(of_one(), method, params.clone()).await;
        let one = one.unwrap();
        assert_eq!(one["revision"], 2, "{method}");
        assert_eq!(one["nonce"], Value::Null, "{method}");
        let served = prepare(World::served(), method, params.clone()).await;
        assert_eq!(served.unwrap()["nonce"], "nonce-2", "{method}");
        let extra = match method {
            "enterprise.removeOrganization" => json!({ "admins": [] }),
            _ => json!({ "organization": "o2" }),
        };
        let extra = prepare(of_one(), method, with(&params, extra)).await;
        assert_eq!(extra, nothing("invalid_request"), "{method}");
    }
    let other = prepare(of_one(), "enterprise.leave", json!({})).await;
    assert_eq!(other, nothing("invalid_request"));
    let (method, params, _) = changes().remove(0);
    let empty = prepare(World::holding(None), method, params).await;
    assert_eq!(empty, nothing("unavailable"));
}

fn everyone(count: u8, organizations: usize) -> AdminPeopleAnswer {
    let organization = || nessa_enterprise::application::AdminPersonOrg {
        organization: world::org(&"o".repeat(200)),
        name: OrgName::new("n".repeat(64)).unwrap(),
    };
    AdminPeopleAnswer::Page(AdminPeoplePage {
        people: (1..=count)
            .map(|seed| AdminPerson {
                person: person(seed),
                name: PersonName::new("Ada").unwrap(),
                email: None,
                standing: Standing::Active,
                organizations: (0..organizations).map(|_| organization()).collect(),
            })
            .collect(),
        after: Some(person(count)),
    })
}

#[tokio::test]
async fn people_are_paged_and_a_page_too_large_goes_on_from_its_last() {
    let with = |people| World { people, ..of_one() };
    let page = says::<EnterpriseListPeople>(with(everyone(2, 1)), json!({ "standing": "active" }));
    let page = page.await.unwrap();
    assert_eq!(page["items"].as_array().unwrap().len(), 2);
    assert_eq!(page["next"], person(2).as_str());
    let cut = says::<EnterpriseListPeople>(with(everyone(8, 200)), json!({})).await;
    let cut = cut.unwrap();
    let kept = cut["items"].as_array().unwrap().len();
    assert!((1..8).contains(&kept), "{kept}");
    assert_eq!(cut["next"], cut["items"][kept - 1]["person"]);
    let none = says::<EnterpriseListPeople>(with(everyone(1, 9_000)), json!({})).await;
    assert_eq!(none, nothing("too_large"));
}

#[tokio::test]
async fn people_are_refused_as_the_authority_says() {
    let mut world = of_one();
    world.people = AdminPeopleAnswer::Refused(Refusal::NotPermitted);
    let member = says::<EnterpriseListPeople>(world, json!({})).await;
    assert_eq!(member, refused(Refusal::NotPermitted));
    let lost = says::<EnterpriseListPeople>(of_one(), json!({})).await;
    assert_eq!(lost, nothing("unavailable"));
    for bad in [
        json!({ "query": "q".repeat(257) }),
        json!({ "after": "nobody" }),
        json!({ "standing": "asleep" }),
    ] {
        let answer = says::<EnterpriseListPeople>(of_one(), bad).await;
        assert_eq!(answer, nothing("invalid_request"));
    }
}

#[tokio::test]
async fn a_gateway_without_an_enterprise_says_so() {
    let (mut area, _) = of_one().linked();
    area.linked = None;
    let not_configured = || nothing("not_supported");
    let none = || json!({});
    let status = ask::<EnterpriseGet>(&area, &caller(), none()).await;
    assert_eq!(status, not_configured());
    let leave = ask::<EnterpriseLeave>(&area, &caller(), none()).await;
    assert_eq!(leave, not_configured());
    for (method, params, _) in changes() {
        let given = with(&params, json!({ "ifRevision": 2 }));
        assert_eq!(change(&area, method, given).await, not_configured());
    }
}
