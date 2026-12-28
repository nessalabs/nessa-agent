use std::sync::Arc;

use nessa_auth::{
    application::group_admin::GroupAdmin, application::group_admin::GroupAdminError,
    application::group_admin::GroupChangeOutcome, application::group_admin::GroupChangeRequest,
    application::group_admin::GroupsView, application::group_admin::OwnerReach,
    application::group_admin::OwnerWorkStores, application::group_admin::ReachedGroup,
    application::group_admin::ReachingPerson,
};
use nessa_auth::{application::ports::AccessError, application::ports::PortFuture};
use nessa_auth::{
    domain::GroupId, domain::GroupName, domain::OrganizationId, domain::PersonName,
    domain::PrincipalId,
};
use nessa_contract_people::methods::{OwnersList, OwnersListPeople};
use nessa_gateway_frame::testing::{owner, person};
use nessa_gateway_frame::{Handle, Refused};
use nessa_gateway_people::OwnersArea;
use nessa_product_values::{Method, SharedRefusal};
use nessa_protocol::protocol::MAX_PAYLOAD_BYTES;
use serde_json::{json, Value};

struct Reach(Result<OwnerReach, AccessError>);

impl GroupAdmin for Reach {
    fn owners<'a>(
        &'a self,
        organization: &'a OrganizationId,
        person: &'a PrincipalId,
    ) -> PortFuture<'a, OwnerReach, AccessError> {
        assert_eq!((organization.as_str(), person.as_str()), ("acme", "ada"));
        Box::pin(async { self.0.clone() })
    }

    fn groups<'a>(&'a self, _: &'a OrganizationId) -> PortFuture<'a, GroupsView, GroupAdminError> {
        Box::pin(async { Err(GroupAdminError::Unavailable) })
    }

    fn change<'a>(
        &'a self,
        _: GroupChangeRequest,
        _: &'a OwnerWorkStores,
    ) -> PortFuture<'a, GroupChangeOutcome, GroupAdminError> {
        Box::pin(async { Err(GroupAdminError::Unavailable) })
    }
}

fn reaching(id: &str, name: &str) -> ReachingPerson {
    ReachingPerson {
        principal: PrincipalId::new(id).unwrap(),
        name: Some(PersonName::new(name).unwrap()),
        you: id == "ada",
    }
}

fn group(id: &str, name: &str, depth: usize, people: Vec<ReachingPerson>) -> ReachedGroup {
    ReachedGroup {
        id: GroupId::new(id).unwrap(),
        name: GroupName::new(name).unwrap(),
        depth,
        people,
    }
}

async fn ask<M: Method>(
    reach: Result<Vec<ReachedGroup>, AccessError>,
    params: Value,
) -> Result<Value, Refused<M::Error>>
where
    OwnersArea: Handle<M>,
{
    let area = OwnersArea {
        groups: Arc::new(Reach(reach.map(|groups| OwnerReach {
            revision: 7,
            groups,
        }))),
    };
    let caller = owner(person("ada", "acme"));
    let answer = area.handle(&caller, serde_json::from_value(params).unwrap());
    answer
        .await
        .map(|answer| serde_json::to_value(answer).unwrap())
}

fn of(kind: &str, id: &str) -> Value {
    json!({ "owner": { "kind": kind, "id": id } })
}

fn teams() -> Vec<ReachedGroup> {
    let both = || vec![reaching("ben", "Ben"), reaching("ada", "Ada")];
    vec![
        group("root", "All", 0, both()),
        group("web", "Web", 1, vec![reaching("ada", "Ada")]),
        group("design", "Design", 1, both()),
    ]
}

#[test]
fn both_owner_reads_have_their_handler() {
    let area = OwnersArea {
        groups: Arc::new(Reach(Err(AccessError::Unavailable))),
    };
    let routes = area.routes();
    for name in nessa_contract_people::methods::names::ALL {
        assert_eq!(
            routes.answers(name),
            ["owners.list", "owners.listPeople"].contains(name),
            "{name}"
        );
    }
}

#[tokio::test]
async fn the_caller_comes_first_then_the_deepest_groups_by_name() {
    let choices = ask::<OwnersList>(Ok(teams()), json!({})).await.unwrap();
    let group = |id: &str, name: &str, people: u64| json!({ "owner": { "kind": "group", "id": id }, "name": name, "people": people });
    assert_eq!(
        choices,
        json!({
            "revision": 7,
            "items": [
                { "owner": { "kind": "person", "id": "ada" }, "name": null, "people": 1 },
                group("design", "Design", 2),
                group("web", "Web", 1),
                group("root", "All", 2),
            ],
        })
    );
}

#[tokio::test]
async fn who_reaches_an_owner_is_read_from_what_the_caller_reaches() {
    let everyone = ask::<OwnersListPeople>(Ok(teams()), of("group", "root")).await;
    assert_eq!(
        everyone.unwrap(),
        json!({
            "items": [
                { "principalId": "ada", "displayName": "Ada", "you": true },
                { "principalId": "ben", "displayName": "Ben", "you": false },
            ],
            "complete": true,
        })
    );
    let yours = ask::<OwnersListPeople>(Ok(teams()), of("person", "ada")).await;
    assert_eq!(
        yours.unwrap()["items"],
        json!([{ "principalId": "ada", "displayName": "Ada", "you": true }])
    );
    for elsewhere in [of("group", "sales"), of("person", "ben")] {
        assert_eq!(
            ask::<OwnersListPeople>(Ok(teams()), elsewhere).await,
            Err(Refused::Shared(SharedRefusal::NotAllowed))
        );
    }
    assert_eq!(
        ask::<OwnersListPeople>(Ok(teams()), of("team", "root")).await,
        Err(Refused::Shared(SharedRefusal::InvalidRequest))
    );
}

#[tokio::test]
async fn a_registry_that_does_not_answer_is_told_from_one_that_refuses() {
    for (error, refused) in [
        (AccessError::Unavailable, SharedRefusal::Unavailable),
        (AccessError::Denied, SharedRefusal::NotAllowed),
    ] {
        assert_eq!(
            ask::<OwnersList>(Err(error), json!({})).await,
            Err(Refused::Shared(refused))
        );
        assert_eq!(
            ask::<OwnersListPeople>(Err(error), of("group", "root")).await,
            Err(Refused::Shared(refused))
        );
    }
}

#[tokio::test]
async fn a_list_too_long_for_one_answer_is_cut_and_says_so() {
    let wide = |number: usize| ReachingPerson {
        principal: PrincipalId::new(format!("{number:03}{}", "\\".repeat(253))).unwrap(),
        name: Some(PersonName::new("\u{1F600}".repeat(64)).unwrap()),
        you: false,
    };
    let many = vec![group("root", "All", 0, (0..300).map(wide).collect())];
    let page = ask::<OwnersListPeople>(Ok(many), of("group", "root"))
        .await
        .unwrap();
    assert_eq!(page["complete"], false);
    let listed = page["items"].as_array().unwrap().len();
    assert!((1..=128).contains(&listed), "{listed}");
    assert!(page.to_string().len() <= MAX_PAYLOAD_BYTES as usize - 900);
}
