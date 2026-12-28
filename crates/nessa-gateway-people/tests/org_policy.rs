#[path = "support/world.rs"]
mod world;

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use nessa_auth::application::ports::AccessError;
use nessa_auth::{
    application::org_publication::OrganizationSnapshot,
    application::org_publication::RuleChangeError,
};
use nessa_auth::{domain::DirectoryListing, domain::OrganizationRule};
use nessa_contract_people::methods::{OrganizationGetPolicy, OrganizationSetPolicy};
use nessa_gateway_frame::testing::{ask, Happened, Said};
use nessa_gateway_people::{OrgPolicyArea, RuleFollower};
use serde_json::{json, Value};
use world::{caller, view, At, Registry, World, NOW_MS};

#[derive(Default)]
struct Told(AtomicUsize);

impl RuleFollower for Told {
    fn rule_changed(&self) {
        self.0.fetch_add(1, Ordering::SeqCst);
    }
}

const CLOSED: OrganizationRule = OrganizationRule {
    directory: DirectoryListing::Hidden,
    sharing_out: false,
    sharing_in: false,
};

fn area(registry: Registry, world: Option<World>) -> (OrgPolicyArea, Arc<Registry>, Arc<Told>) {
    let registry = Arc::new(registry);
    let told = Arc::new(Told::default());
    let area = OrgPolicyArea {
        registry: registry.clone(),
        linked: world.and_then(|world| world.area().linked),
        follower: told.clone(),
        clock: Arc::new(At(NOW_MS)),
    };
    (area, registry, told)
}

#[test]
fn both_rule_methods_have_their_handler() {
    let routes = area(Registry::default(), None).0.routes();
    for name in nessa_contract_people::methods::names::ALL {
        assert_eq!(
            routes.answers(name),
            ["organization.getPolicy", "organization.setPolicy"].contains(name),
            "{name}"
        );
    }
}

async fn get(registry: Registry, world: Option<World>) -> Result<Value, Said> {
    ask::<OrganizationGetPolicy>(&area(registry, world).0, &caller(), json!({})).await
}

fn choosing(rule: OrganizationRule) -> Registry {
    let mut registry = Registry::default();
    registry.held = registry.held.map(|held| OrganizationSnapshot {
        rule: Some(rule),
        ..held
    });
    registry
}

#[tokio::test]
async fn the_rule_is_the_chosen_one_or_the_enterprises() {
    let open = json!({ "directory": "listed", "sharingOut": true, "sharingIn": true });
    let closed = json!({ "directory": "hidden", "sharingOut": false, "sharingIn": false });
    let alone = get(Registry::default(), None).await.unwrap();
    assert_eq!(
        alone,
        json!({ "revision": 4, "rule": open, "chosen": false })
    );
    let mut parts = view(false, 2);
    parts.policy = nessa_enterprise::link::publication::policy_of(CLOSED);
    let enterprise = get(Registry::default(), Some(World::holding(Some(parts)))).await;
    let enterprise = enterprise.unwrap();
    assert_eq!(enterprise["rule"], closed);
    assert_eq!(enterprise["chosen"], false);
    let chosen = get(choosing(CLOSED), Some(World::served())).await;
    let chosen = chosen.unwrap();
    assert_eq!(chosen["rule"], closed);
    assert_eq!(chosen["chosen"], true);
    let away = Registry {
        held: Err(AccessError::Unavailable),
        ..Registry::default()
    };
    let away = get(away, None).await;
    let unavailable = (Happened::Nothing, "unavailable", None);
    assert_eq!(away, Err(unavailable));
}

#[tokio::test]
async fn a_change_is_recorded_as_the_callers_and_told_to_who_follows_it() {
    let (area, registry, told) = area(Registry::default(), None);
    let rule = json!({ "directory": "hidden", "sharingOut": false, "sharingIn": false });
    let set = json!({ "ifRevision": 4, "rule": rule });
    let set = ask::<OrganizationSetPolicy>(&area, &caller(), set).await;
    assert_eq!(set, Ok(json!({ "revision": 5 })));
    let asked = registry.asked.lock().unwrap().clone();
    assert_eq!(asked.len(), 1);
    assert_eq!(asked[0].rule, Some(CLOSED));
    assert_eq!(asked[0].base_revision, 4);
    assert_eq!(&asked[0].initiator, caller().principal());
    assert_eq!(asked[0].at, NOW_MS / 1_000);
    assert_eq!(told.0.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn a_refused_change_says_why_and_who_follows_it_hears_only_what_may_have_happened() {
    let moved = Some(json!({ "revision": 9 }));
    let cases = [
        (
            RuleChangeError::RevisionConflict { revision: 9 },
            (Happened::Nothing, "revision_moved", moved),
            0,
        ),
        (
            RuleChangeError::NotMember,
            (Happened::Nothing, "not_allowed", None),
            0,
        ),
        (
            RuleChangeError::Capacity,
            (Happened::Nothing, "organization_policy_limit_reached", None),
            0,
        ),
        (
            RuleChangeError::Unavailable,
            (Happened::Unknown, "unavailable", None),
            1,
        ),
    ];
    for (error, said, heard) in cases {
        let registry = Registry {
            rules: Err(error),
            ..Registry::default()
        };
        let (area, _, told) = area(registry, None);
        let set = json!({ "ifRevision": 4, "rule": null });
        let answer = ask::<OrganizationSetPolicy>(&area, &caller(), set).await;
        assert_eq!(answer, Err(said), "{error:?}");
        assert_eq!(told.0.load(Ordering::SeqCst), heard, "{error:?}");
    }
}
