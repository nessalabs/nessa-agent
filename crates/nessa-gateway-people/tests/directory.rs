#[path = "support/asking.rs"]
mod asking;
#[path = "support/world.rs"]
mod world;

use asking::{ask, Happened, Said};
use nessa_auth::application::ports::AccessError;
use nessa_enterprise::domain::{Membership, TeamMembers};
use nessa_protocol::product::methods::{DirectorySearch, DirectoryTeams};
use serde_json::{json, Value};
use world::{caller, org, person, team, view, World, NOW_MS};

fn nothing(code: &'static str) -> Result<Value, Said> {
    Err((Happened::Nothing, code, None))
}

async fn search(world: World, params: Value) -> Result<Value, Said> {
    ask::<DirectorySearch>(&world.area(), &caller(), params).await
}

async fn teams(world: World, organization: &str) -> Result<Value, Said> {
    let params = json!({ "organization": organization });
    ask::<DirectoryTeams>(&world.area(), &caller(), params).await
}

#[tokio::test]
async fn a_search_finds_people_and_goes_on_after_the_last() {
    let mut parts = view(false, 2);
    let lins = |count| {
        (0..count).map(move |seed: u8| {
            let known = view(false, 2).people.remove(0);
            nessa_enterprise::domain::ViewPerson::from_parts(
                person(seed + 100),
                known.bindings().cloned().collect(),
                None,
                nessa_auth::domain::PersonName::new(format!("Lin {seed:02}")).unwrap(),
                known.standing(),
                None,
                nessa_enterprise::domain::Revision::FIRST,
            )
        })
    };
    parts.people.extend(lins(40));
    parts.memberships.extend((0..40).map(|seed| Membership {
        person: person(seed + 100),
        organization: org("o1"),
    }));
    let held = parts.clone();
    let first = search(World::holding(Some(held)), json!({ "query": "lin" })).await;
    let first = first.unwrap();
    assert_eq!(first["people"].as_array().unwrap().len(), 32);
    assert_eq!(first["people"][0]["name"], "Lin 00");
    assert_eq!(first["people"][0]["organizations"][0]["organization"], "o1");
    let onward = json!({ "query": "lin", "after": first["after"] });
    let rest = search(World::holding(Some(parts.clone())), onward.clone()).await;
    let rest = rest.unwrap();
    assert_eq!(rest["people"].as_array().unwrap().len(), 8);
    assert_eq!(rest["people"][0]["name"], "Lin 32");
    assert_eq!(rest["after"], Value::Null);
    parts.revision = nessa_enterprise::domain::Revision::FIRST;
    let stale = search(World::holding(Some(parts)), onward).await;
    assert_eq!(stale, nothing("directory_cursor_stale"));
}

#[tokio::test]
async fn a_search_is_refused_when_its_view_or_its_question_is_not_good() {
    let mut late = World::served();
    late.now_ms = NOW_MS + 60_001;
    let old = search(late, json!({ "query": "a" })).await;
    assert_eq!(old, nothing("directory_view_too_old"));
    let empty = search(World::holding(None), json!({ "query": "a" })).await;
    assert_eq!(empty, nothing("enterprise_unavailable"));
    for bad in [
        json!({ "query": "q".repeat(129) }),
        json!({ "query": "a", "after": "nowhere" }),
    ] {
        assert_eq!(
            search(World::served(), bad).await,
            nothing("invalid_request")
        );
    }
    let (mut area, _) = World::served().linked();
    area.linked = None;
    let none = ask::<DirectorySearch>(&area, &caller(), json!({ "query": "a" })).await;
    assert_eq!(none, nothing("enterprise_not_configured"));
}

#[tokio::test]
async fn an_organizations_own_teams_come_from_its_registry() {
    let own = teams(World::served(), "o1").await.unwrap();
    assert_eq!(
        own,
        json!({
            "teams": [{
                "group": "group-Design",
                "name": "Design",
                "members": [person(6).as_str()],
            }],
            "complete": true,
        })
    );
    let mut away = World::served();
    away.registry.held = Err(AccessError::Unavailable);
    assert_eq!(teams(away, "o1").await, nothing("enterprise_unavailable"));
}

#[tokio::test]
async fn another_organizations_teams_come_from_the_view_by_name() {
    let mut parts = view(false, 2);
    parts.teams = vec![team("o2", "Sales"), team("o2", "Legal")];
    parts.team_members = vec![TeamMembers {
        organization: org("o2"),
        group: team("o2", "Legal").group,
        members: [person(6)].into(),
    }];
    let listed = teams(World::holding(Some(parts.clone())), "o2").await;
    let listed = listed.unwrap();
    assert_eq!(listed["teams"][0]["name"], "Legal");
    assert_eq!(listed["teams"][0]["members"], json!([person(6).as_str()]));
    assert_eq!(listed["teams"][1]["name"], "Sales");
    assert_eq!(listed["teams"][1]["members"], Value::Null);
    for organization in ["o1", "o2"] {
        let mut late = World::holding(Some(parts.clone()));
        late.now_ms = NOW_MS + 60_001;
        let old = teams(late, organization).await;
        assert_eq!(old, nothing("directory_view_too_old"), "{organization}");
        let empty = teams(World::holding(None), organization).await;
        assert_eq!(empty, nothing("enterprise_unavailable"), "{organization}");
    }
    assert_eq!(teams(World::served(), "").await, nothing("invalid_request"));
}
