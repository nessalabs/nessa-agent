use std::sync::Arc;

use async_trait::async_trait;
use nessa_contract_desk::methods::{BrowserPagesList, WindowPublishBrowserPages};
use nessa_gateway_desk::{BrowserPagesArea, NoProject, SeesProjects};
use nessa_gateway_frame::testing::{ask, owner_on, person, Happened, Said, StandInConnection};
use nessa_gateway_frame::{Caller, ConnectionIds, OnConnection, UntilItEnds};
use nessa_protocol::protocol::LISTED_ROOM_BYTES;
use serde_json::{json, Value};

const SITE: &str = "default";
const DOCS: &str = "ch_aaaaaaaaaa";
const LATER: &str = "ch_bbbbbbbbbb";

struct Projects;

#[async_trait]
impl SeesProjects for Projects {
    async fn may_see(&self, _: &Caller, project: &str) -> Result<(), NoProject> {
        match project {
            SITE | DOCS => Ok(()),
            LATER => Err(NoProject::Unavailable),
            _ => Err(NoProject::NotFound),
        }
    }
}

struct Desk {
    area: Arc<BrowserPagesArea>,
    ids: ConnectionIds,
}

struct Window {
    id: String,
    connection: StandInConnection,
    person: &'static str,
    _open: UntilItEnds,
}

fn desk() -> Desk {
    Desk {
        area: BrowserPagesArea::new(Arc::new(Projects)),
        ids: ConnectionIds::default(),
    }
}

impl Desk {
    fn window(&self, person: &'static str) -> Window {
        let connection = StandInConnection::with_room_for(1, &self.ids);
        let _open = self.area.opened(connection.opened(person, "acme"));
        Window {
            id: uuid::Uuid::new_v4().to_string(),
            connection,
            person,
            _open,
        }
    }

    async fn publish(&self, window: &Window, tabs: Value, visits: Value) -> Result<Value, Said> {
        let told = json!({
            "requestId": "told-1", "tabs": tabs, "visits": visits, "complete": true,
        });
        self.publish_all(window, told).await
    }

    async fn publish_all(&self, window: &Window, mut told: Value) -> Result<Value, Said> {
        let said = told.as_object_mut().unwrap();
        said.entry("windowId").or_insert_with(|| json!(window.id));
        said.entry("revision").or_insert_with(|| json!(1));
        let caller = owner_on(&window.connection, person(window.person, "acme"));
        ask::<WindowPublishBrowserPages>(&*self.area, &caller, told).await
    }

    async fn list(&self, of: &'static str, project: &str) -> Result<Value, Said> {
        let phone = StandInConnection::with_room_for(1, &self.ids);
        let caller = owner_on(&phone, person(of, "acme"));
        ask::<BrowserPagesList>(&*self.area, &caller, json!({ "projectId": project })).await
    }

    async fn addresses(&self, of: &'static str, project: &str) -> Vec<(String, bool)> {
        let list = self.list(of, project).await.unwrap();
        let items = list["items"].as_array().unwrap().iter();
        items
            .map(|page| {
                let address = page["address"].as_str().unwrap().to_owned();
                (address, page["open"].as_bool().unwrap())
            })
            .collect()
    }
}

fn tab(project: &str, address: &str, at: u64) -> Value {
    json!({ "projectId": project, "pageId": format!("tab:{address}"), "title": "A page",
            "address": address, "visitedAtMs": at })
}

fn visit(address: &str, at: u64) -> Value {
    json!({ "pageId": format!("visit:{at}"), "title": "", "address": address, "visitedAtMs": at })
}

fn seen(pages: &[(&str, bool)]) -> Vec<(String, bool)> {
    let owned = |(address, open): &(&str, bool)| ((*address).to_owned(), *open);
    pages.iter().map(owned).collect()
}

#[tokio::test]
async fn spec_browserpages_001_open_tabs_first() {
    let desk = desk();
    let window = desk.window("ada");
    let tabs = json!([tab(SITE, "a", 1), tab(DOCS, "b", 2), tab(SITE, "c", 3)]);
    let visits = json!([visit("old", 4), visit("new", 9), visit("a", 8)]);
    desk.publish(&window, tabs, visits).await.unwrap();
    let site = [("c", true), ("a", true), ("new", false), ("old", false)];
    assert_eq!(desk.addresses("ada", SITE).await, seen(&site));
    let docs = [("b", true), ("new", false), ("a", false), ("old", false)];
    assert_eq!(desk.addresses("ada", DOCS).await, seen(&docs));
}

#[tokio::test]
async fn spec_browserpages_002_told_again_and_gone_with_its_connection() {
    let desk = desk();
    let (first, second) = (desk.window("ada"), desk.window("ada"));
    let tabs = |address| json!([tab(SITE, address, 1)]);
    let same = || json!([visit("seen", 2)]);
    desk.publish(&first, tabs("a"), same()).await.unwrap();
    desk.publish(&first, tabs("b"), same()).await.unwrap();
    desk.publish(&second, tabs("b2"), same()).await.unwrap();
    let mut both = desk.addresses("ada", SITE).await;
    both.sort();
    assert_eq!(both, seen(&[("b", true), ("b2", true), ("seen", false)]));
    drop(first);
    let left = seen(&[("b2", true), ("seen", false)]);
    assert_eq!(desk.addresses("ada", SITE).await, left);
    drop(second);
    let nothing = desk.list("ada", SITE).await.unwrap();
    assert_eq!(nothing, json!({ "items": [], "complete": true }));
}

#[tokio::test]
async fn spec_browserpages_002_a_window_that_connected_again() {
    let desk = desk();
    let (left, now) = (desk.window("ada"), desk.window("ada"));
    let said = |revision: u64, address| {
        json!({ "requestId": "r", "windowId": left.id, "revision": revision, "complete": true,
                "tabs": [tab(SITE, address, 1)], "visits": [] })
    };
    desk.publish_all(&left, said(1, "old")).await.unwrap();
    desk.publish_all(&now, said(2, "new")).await.unwrap();
    assert_eq!(desk.addresses("ada", SITE).await, seen(&[("new", true)]));
    desk.publish_all(&left, said(1, "old")).await.unwrap();
    assert_eq!(desk.addresses("ada", SITE).await, seen(&[("new", true)]));
    drop(left);
    assert_eq!(desk.addresses("ada", SITE).await, seen(&[("new", true)]));
}

#[tokio::test]
async fn spec_browserpages_003_another_person() {
    let desk = desk();
    let window = desk.window("ada");
    let tabs = json!([tab(SITE, "a", 1)]);
    desk.publish(&window, tabs, json!([visit("b", 1)]))
        .await
        .unwrap();
    assert_eq!(desk.addresses("grace", SITE).await, seen(&[]));
}

#[tokio::test]
async fn spec_browserpages_003_a_project_the_caller_may_not_see() {
    let desk = desk();
    for (project, code) in [("theirs", "project_not_found"), (LATER, "unavailable")] {
        let (happened, told, _) = desk.list("ada", project).await.unwrap_err();
        assert_eq!((happened, told), (Happened::Nothing, code));
    }
}

#[tokio::test]
async fn spec_browserpages_004_more_than_fits() {
    let desk = desk();
    let window = desk.window("ada");
    let tabs: Vec<_> = (0..150)
        .map(|at| tab(SITE, &format!("t{at}"), at))
        .collect();
    let visits: Vec<_> = (0..150).map(|at| visit(&format!("v{at}"), at)).collect();
    desk.publish(&window, json!(tabs), json!(visits))
        .await
        .unwrap();
    let list = desk.list("ada", SITE).await.unwrap();
    assert_eq!(list["items"].as_array().unwrap().len(), 200);
    assert_eq!(list["complete"], false);
    let long: Vec<_> = (0..40)
        .map(|at| visit(&format!("{at}{}", "a".repeat(2_000)), at))
        .collect();
    desk.publish(&window, json!([]), json!(long)).await.unwrap();
    let list = desk.list("ada", SITE).await.unwrap();
    let listed = list["items"].as_array().unwrap().len();
    assert!((25..40).contains(&listed));
    assert!(list["items"].to_string().len() <= LISTED_ROOM_BYTES);
    assert_eq!(list["complete"], false);
    let cut = json!({ "requestId": "r", "tabs": [], "visits": [], "complete": false });
    desk.publish_all(&window, cut).await.unwrap();
    assert_eq!(desk.list("ada", SITE).await.unwrap()["complete"], false);
}

#[tokio::test]
async fn spec_browserpages_004_what_is_not_a_page() {
    let desk = desk();
    let window = desk.window("ada");
    desk.publish(&window, json!([tab(SITE, "kept", 1)]), json!([]))
        .await
        .unwrap();
    let many: Vec<_> = (0..201).map(|at| visit("a", at)).collect();
    for visits in [
        json!(many),
        json!([visit("", 1)]),
        json!([visit(&"a".repeat(2_049), 1)]),
        json!([visit("late", 1 << 60)]),
    ] {
        let (_, code, _) = desk.publish(&window, json!([]), visits).await.unwrap_err();
        assert_eq!(code, "invalid_request");
    }
    let nowhere = json!([tab("elsewhere", "a", 1)]);
    let (_, code, _) = desk.publish(&window, nowhere, json!([])).await.unwrap_err();
    assert_eq!(code, "invalid_request");
    let unnamed = json!({ "requestId": "", "tabs": [], "visits": [], "complete": true });
    let (_, code, _) = desk.publish_all(&window, unnamed).await.unwrap_err();
    assert_eq!(code, "invalid_request");
    assert_eq!(desk.addresses("ada", SITE).await, seen(&[("kept", true)]));
}
