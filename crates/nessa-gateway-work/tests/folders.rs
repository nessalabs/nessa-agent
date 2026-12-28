use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use nessa_agent_ports::agent_execution::sessions::ArtifactName;
use nessa_artifacts::application::{Arranged, ArtifactStore, Folder};
use nessa_artifacts::domain::{FolderId, Place, ProjectId};
use nessa_artifacts::infrastructure::{
    Faults, FaultyRecords, Gate, MemoryBytes, MemoryRecords, RecordsFault,
};
use nessa_auth_ports::domain::{GroupId, OrganizationId, Owner, OwnerRef};
use nessa_chat_artifacts::{FoldersPage, LibraryChange};
use nessa_conversation::application::{
    ConversationCaller, ConversationLimits, ConversationService, ConversationWiring,
};
use nessa_conversation::domain::ChannelId;
use nessa_conversation_stores::conversation_test_support::{
    artifact_store_wiring, fixture, fixture_with_wiring,
};
use nessa_gateway_frame::testing::{connected, person, KeptEnds, StandInGate, StandInWire, Told};
use nessa_gateway_frame::{Caller, LaneSizes, Lanes, Refusal, WayIn};
use nessa_gateway_frame_core::Happened;
use nessa_gateway_work::folders::{
    FoldersArea, Library, LibraryDoor, LibraryRule, NotArranged, ServiceLibrary, Unread,
};
use nessa_product_values::SharedRefusal;
use serde_json::{json, Value};

const ABSENT: &str = "0123456789abcdef0123456789abcdef";
const STORE: &str = "unavailable";
const CHANGES: [&str; 4] = [
    "folders.create",
    "folders.rename",
    "folders.move",
    "folders.delete",
];

struct Gateway {
    areas: WayIn<StandInWire>,
    _service: Option<ConversationService>,
}

struct Door(Result<(), SharedRefusal>);

#[async_trait]
impl LibraryDoor for Door {
    async fn open(&self, _: &Caller) -> Result<(), SharedRefusal> {
        self.0
    }
}

impl Gateway {
    fn over(library: Arc<dyn Library>) -> Self {
        Self::behind(Door(Ok(())), Some(library))
    }

    fn behind(door: Door, library: Option<Arc<dyn Library>>) -> Self {
        let area = FoldersArea {
            door: Arc::new(door),
            library,
        };
        Self {
            areas: WayIn::new(area.routes(), StandInWire::default()),
            _service: None,
        }
    }

    async fn asked_by(&self, who: &str, method: &str, params: Value) -> Told {
        let ends = Arc::new(KeptEnds::default());
        let request = self
            .areas
            .request(
                method,
                "frame".into(),
                params,
                connected(person(who, "org")),
                ends,
            )
            .expect("the area has the method");
        let admitted = self
            .areas
            .admit(&lanes(), request)
            .expect("the lanes are free");
        self.areas.answer(admitted, &StandInGate::default()).await
    }

    async fn answer(&self, method: &str, params: Value) -> Value {
        match self.asked_by("ann", method, params).await {
            Told::Answer(answer) => answer,
            Told::Refusal(refusal) => panic!("{method} was refused: {refusal:?}"),
        }
    }

    async fn refusal(&self, method: &str, params: Value) -> (&'static str, Happened) {
        refused(self.asked_by("ann", method, params).await)
    }

    async fn made(&self, name: &str, place: Value) -> String {
        let params = json!({"requestId": format!("make {name}"), "name": name, "place": place});
        let made = self.answer("folders.create", params).await;
        made["folder"]["folderId"].as_str().unwrap().to_owned()
    }

    async fn shown(&self) -> Vec<Value> {
        let page = self.answer("folders.list", json!({})).await;
        page["items"].as_array().unwrap().clone()
    }
}

fn lanes() -> Lanes {
    Lanes::new(LaneSizes {
        requests: 1,
        controls: 1,
        record_reads: 1,
        upload_begins: 1,
        artifact_reads: 1,
        change_reads: 1,
        deletions: 1,
    })
}

fn refused(told: Told) -> (&'static str, Happened) {
    match told {
        Told::Refusal(Refusal { code, happened, .. }) => (code, happened),
        Told::Answer(answer) => panic!("it was answered: {answer}"),
    }
}

fn changing(method: &str, folder: &str) -> Value {
    match method {
        "folders.create" => json!({"requestId": "change", "name": "New", "place": {}}),
        "folders.rename" => {
            json!({"requestId": "change", "folderId": folder, "ifName": "Trips", "name": "Travel"})
        }
        "folders.move" => json!({"requestId": "change", "folderId": folder, "place": {}}),
        _ => json!({"requestId": "change", "folderId": folder}),
    }
}

fn real() -> (Gateway, Faults<RecordsFault>) {
    let faults = Faults::default();
    let records = FaultyRecords::new(Arc::new(MemoryRecords::default()), faults.clone());
    let store = ArtifactStore::new(Arc::new(records), Arc::new(MemoryBytes::default()));
    let (chat_parts, built_artifacts) = artifact_store_wiring(store);
    let (service, ..) = fixture_with_wiring(
        ConversationLimits::default(),
        ConversationWiring {
            chat_parts: Some(chat_parts),
            ..ConversationWiring::default()
        },
    );
    let mut gateway = over(built_artifacts.get());
    gateway._service = Some(service);
    (gateway, faults)
}

fn over(artifacts: Arc<nessa_chat_artifacts::ChatArtifacts>) -> Gateway {
    Gateway::over(Arc::new(ServiceLibrary(artifacts)))
}

type ListAsk = (Option<ChannelId>, u64, usize);

struct Answers {
    arranges: NotArranged,
    lists: Option<Vec<Folder>>,
    listed: Mutex<Vec<ListAsk>>,
    asked: Mutex<Vec<ConversationCaller>>,
}

impl Answers {
    fn arranging(arranges: NotArranged) -> Arc<Self> {
        Arc::new(Self {
            arranges,
            lists: None,
            listed: Mutex::default(),
            asked: Mutex::default(),
        })
    }
}

#[async_trait]
impl Library for Answers {
    async fn folders(
        &self,
        reader: ConversationCaller,
        project: Option<ChannelId>,
        after: u64,
        limit: usize,
    ) -> Result<FoldersPage, Unread> {
        self.asked.lock().unwrap().push(reader);
        self.listed.lock().unwrap().push((project, after, limit));
        let folders = self.lists.clone().ok_or(Unread)?;
        Ok(FoldersPage {
            folders,
            next: Some(9),
        })
    }

    async fn arrange(
        &self,
        by: ConversationCaller,
        _: LibraryChange,
    ) -> Result<Arranged, NotArranged> {
        self.asked.lock().unwrap().push(by);
        Err(self.arranges)
    }
}

#[tokio::test]
async fn spec_workarea_004_each_method_does_its_work() {
    let (gateway, _) = real();
    let trips = gateway.made("Trips", json!({})).await;
    let paris = gateway.made("Paris", json!({"folderId": trips})).await;
    assert_eq!(
        gateway.shown().await,
        [
            json!({"folderId": trips, "name": "Trips", "place": {}, "reach": "own", "revision": 1}),
            json!({"folderId": paris, "name": "Paris", "place": {"folderId": trips}, "reach": "own", "revision": 1}),
        ]
    );
    let renamed =
        json!({"requestId": "rename", "folderId": trips, "ifName": "Trips", "name": "Travel"});
    assert_eq!(
        gateway.answer("folders.rename", renamed).await,
        json!({"requestId": "rename", "folder": {"folderId": trips, "name": "Travel", "place": {}, "revision": 2}})
    );
    let moved = json!({"requestId": "move", "folderId": paris, "place": {}});
    assert_eq!(
        gateway.answer("folders.move", moved).await,
        json!({"requestId": "move", "folder": {"folderId": paris, "name": "Paris", "place": {}, "revision": 2}})
    );
    let deleted = json!({"requestId": "delete", "folderId": trips});
    assert_eq!(
        gateway.answer("folders.delete", deleted).await,
        json!({"requestId": "delete", "applied": true})
    );
    let left = gateway.shown().await;
    assert_eq!(left.len(), 1);
    assert_eq!(left[0]["folderId"], paris.as_str());
}

#[tokio::test]
async fn spec_workarea_004_a_list_goes_on_where_it_stopped() {
    let (gateway, _) = real();
    for number in 0..51 {
        gateway.made(&format!("folder {number}"), json!({})).await;
    }
    let first = gateway.answer("folders.list", json!({})).await;
    assert_eq!(first["items"].as_array().unwrap().len(), 50);
    let rest = gateway
        .answer("folders.list", json!({"after": first["next"]}))
        .await;
    assert_eq!(rest["items"][0]["name"], "folder 50");
    assert_eq!(rest.get("next"), None);
}

#[tokio::test]
async fn spec_workarea_004_a_list_shows_a_teams_folder_and_the_project_it_is_in() {
    const PROJECT: &str = "ch_abcdefghij";
    let project = ProjectId::new(PROJECT).unwrap();
    let team = OwnerRef::Group(GroupId::new("team").unwrap());
    let library = Arc::new(Answers {
        arranges: NotArranged::Lost,
        lists: Some(vec![Folder {
            id: FolderId::parse(ABSENT).unwrap(),
            owner: Owner::new(OrganizationId::new("org").unwrap(), team),
            name: ArtifactName::new("Trips").unwrap(),
            place: Place::Project(project.clone()),
            project: Some(project),
            change: 3,
        }]),
        listed: Mutex::default(),
        asked: Mutex::default(),
    });
    let gateway = Gateway::over(library.clone());
    let asked = json!({"projectId": PROJECT, "after": "7"});
    assert_eq!(
        gateway.answer("folders.list", asked).await,
        json!({
            "items": [{
                "folderId": ABSENT,
                "name": "Trips",
                "place": {"projectId": PROJECT},
                "projectId": PROJECT,
                "reach": "group",
                "revision": 3
            }],
            "next": "9"
        })
    );
    let project = ChannelId::new(PROJECT).unwrap();
    assert_eq!(*library.listed.lock().unwrap(), [(Some(project), 7, 50)]);
}

#[tokio::test]
async fn spec_workarea_005_a_refused_change_says_why_and_that_nothing_happened() {
    let (gateway, _) = real();
    let trips = gateway.made("Trips", json!({})).await;
    let paris = gateway.made("Paris", json!({"folderId": trips})).await;
    let mut inside = trips.clone();
    for depth in 1..16 {
        inside = gateway
            .made(&format!("depth {depth}"), json!({"folderId": inside}))
            .await;
    }
    let before = gateway.shown().await;
    let nowhere = "ch_abcdefghij";
    for (method, params, code) in [
        (
            "folders.create",
            json!({"name": "New", "place": {"folderId": ABSENT}}),
            "folder_not_found",
        ),
        (
            "folders.create",
            json!({"name": "New", "place": {"projectId": nowhere}}),
            "project_not_found",
        ),
        (
            "folders.create",
            json!({"name": "New", "place": {"folderId": inside}}),
            "library_limit_reached",
        ),
        (
            "folders.create",
            json!({"requestId": "make Trips", "name": "New", "place": {}}),
            "request_reused",
        ),
        (
            "folders.rename",
            json!({"folderId": ABSENT, "ifName": "Trips", "name": "New"}),
            "folder_not_found",
        ),
        (
            "folders.rename",
            json!({"folderId": trips, "ifName": "Old", "name": "New"}),
            "revision_moved",
        ),
        (
            "folders.rename",
            json!({"requestId": "make Trips", "folderId": trips, "ifName": "Trips", "name": "New"}),
            "request_reused",
        ),
        (
            "folders.move",
            json!({"folderId": ABSENT, "place": {}}),
            "folder_not_found",
        ),
        (
            "folders.move",
            json!({"folderId": paris, "place": {"folderId": ABSENT}}),
            "folder_not_found",
        ),
        (
            "folders.move",
            json!({"folderId": paris, "place": {"projectId": nowhere}}),
            "project_not_found",
        ),
        (
            "folders.move",
            json!({"folderId": trips, "place": {"folderId": paris}}),
            "folder_cycle",
        ),
        (
            "folders.move",
            json!({"folderId": paris, "place": {"folderId": inside}}),
            "library_limit_reached",
        ),
        (
            "folders.move",
            json!({"requestId": "make Trips", "folderId": paris, "place": {}}),
            "request_reused",
        ),
        (
            "folders.delete",
            json!({"folderId": ABSENT}),
            "folder_not_found",
        ),
        (
            "folders.delete",
            json!({"requestId": "make Trips", "folderId": paris}),
            "request_reused",
        ),
    ] {
        let mut params = params;
        if params.get("requestId").is_none() {
            params["requestId"] = json!(format!("{method} {code}"));
        }
        assert_eq!(
            gateway.refusal(method, params.clone()).await,
            (code, Happened::No),
            "{method} {params}"
        );
    }
    assert_eq!(gateway.shown().await, before);
}

#[tokio::test]
async fn spec_workarea_005_what_is_not_a_folder_a_name_or_a_place_is_a_bad_request() {
    let library = Answers::arranging(NotArranged::Lost);
    let gateway = Gateway::over(library.clone());
    let both = json!({"folderId": ABSENT, "projectId": "ch_abcdefghij"});
    for (method, field, bad) in [
        ("folders.create", "name", json!("a/b")),
        ("folders.create", "place", both.clone()),
        ("folders.rename", "folderId", json!("no folder")),
        ("folders.rename", "ifName", json!("a/b")),
        ("folders.rename", "name", json!("")),
        ("folders.move", "folderId", json!("no folder")),
        ("folders.move", "place", both),
        ("folders.delete", "folderId", json!("no folder")),
        ("folders.list", "cursor", json!("0")),
        ("folders.list", "cursor", json!("next")),
        ("folders.list", "projectId", json!("no project")),
    ] {
        let mut params = match method {
            "folders.list" => json!({}),
            _ => changing(method, ABSENT),
        };
        params[field] = bad;
        assert_eq!(
            gateway.refusal(method, params).await,
            ("invalid_request", Happened::No),
            "{method} {field}"
        );
    }
    assert!(library.asked.lock().unwrap().is_empty());
}

#[tokio::test]
async fn spec_workarea_005_each_rule_of_the_library_has_its_code_on_each_method() {
    for (rule, codes) in [
        (LibraryRule::FolderNotFound, ["folder_not_found"; 4]),
        (
            LibraryRule::ProjectNotFound,
            ["project_not_found", STORE, "project_not_found", STORE],
        ),
        (
            LibraryRule::NameMoved,
            [STORE, "revision_moved", STORE, STORE],
        ),
        (LibraryRule::Cycle, [STORE, STORE, "folder_cycle", STORE]),
        (
            LibraryRule::OtherOwner,
            ["different_owner", STORE, "different_owner", STORE],
        ),
        (
            LibraryRule::Full,
            [
                "library_limit_reached",
                STORE,
                "library_limit_reached",
                STORE,
            ],
        ),
        (LibraryRule::RequestReused, ["request_reused"; 4]),
        (LibraryRule::Malformed, ["invalid_request"; 4]),
        (LibraryRule::KindChanged, [STORE; 4]),
    ] {
        let gateway = Gateway::over(Answers::arranging(NotArranged::Refused(rule)));
        for (method, code) in CHANGES.into_iter().zip(codes) {
            assert_eq!(
                gateway.refusal(method, changing(method, ABSENT)).await,
                (code, Happened::No),
                "{method} {rule:?}"
            );
        }
    }
}

fn passes() -> RecordsFault {
    let gate = Gate::default();
    gate.open();
    RecordsFault::Slow(gate)
}

#[tokio::test]
async fn spec_workarea_006_a_change_whose_answer_is_lost_is_unknown_and_answered_when_asked_again()
{
    for method in CHANGES {
        let (gateway, faults) = real();
        let shelf = gateway.made("Shelf", json!({})).await;
        let trips = gateway.made("Trips", json!({"folderId": shelf})).await;
        let before = gateway.shown().await;
        let reads = if method == "folders.create" { 1 } else { 2 };
        for _ in 0..reads {
            faults.next(passes());
        }
        faults.next(RecordsFault::OutcomeLost);
        let params = changing(method, &trips);
        assert_eq!(
            gateway.refusal(method, params.clone()).await,
            (STORE, Happened::Unknown),
            "{method}"
        );
        let after = gateway.shown().await;
        assert_ne!(after, before, "{method} was made");
        let answer = gateway.answer(method, params).await;
        assert_eq!(answer["requestId"], "change");
        assert_ne!(answer.get("applied"), Some(&json!(false)));
        assert_eq!(gateway.shown().await, after, "{method} was made once");
    }
}

#[tokio::test]
async fn spec_workarea_006_a_change_the_store_can_not_take_is_unknown() {
    for method in CHANGES {
        let (gateway, faults) = real();
        let trips = gateway.made("Trips", json!({})).await;
        faults.next(RecordsFault::Offline);
        assert_eq!(
            gateway.refusal(method, changing(method, &trips)).await,
            (STORE, Happened::Unknown),
            "{method}"
        );
    }
}

#[tokio::test]
async fn spec_workarea_006_a_list_that_can_not_be_read_changed_nothing() {
    let (gateway, faults) = real();
    faults.next(RecordsFault::Offline);
    assert_eq!(
        gateway.refusal("folders.list", json!({})).await,
        (STORE, Happened::No)
    );
    let (without_a_library, ..) = fixture(ConversationLimits::default());
    let gateway = over(Arc::new(nessa_chat_artifacts::ChatArtifacts::new(
        without_a_library.facts(),
    )));
    assert_eq!(
        gateway.refusal("folders.list", json!({})).await,
        (STORE, Happened::No)
    );
}

#[tokio::test]
async fn spec_workarea_007_whoever_the_door_refuses_reaches_nothing() {
    for (why, code) in [
        (SharedRefusal::NotAllowed, "not_allowed"),
        (SharedRefusal::Unavailable, "unavailable"),
    ] {
        let library = Answers::arranging(NotArranged::Lost);
        let gateway = Gateway::behind(Door(Err(why)), Some(library.clone()));
        for method in CHANGES.into_iter().chain(["folders.list"]) {
            let params = match method {
                "folders.list" => json!({}),
                _ => changing(method, "no folder"),
            };
            assert_eq!(
                gateway.refusal(method, params).await,
                (code, Happened::No),
                "{method}"
            );
        }
        assert!(library.asked.lock().unwrap().is_empty());
    }
}

#[tokio::test]
async fn spec_workarea_007_a_gateway_without_a_library_offers_no_folders() {
    for (door, code) in [
        (Ok(()), "not_supported"),
        (Err(SharedRefusal::NotAllowed), "not_allowed"),
    ] {
        let gateway = Gateway::behind(Door(door), None);
        for method in CHANGES.into_iter().chain(["folders.list"]) {
            let params = match method {
                "folders.list" => json!({}),
                _ => changing(method, ABSENT),
            };
            assert_eq!(
                gateway.refusal(method, params).await,
                (code, Happened::No),
                "{method}"
            );
        }
    }
}

#[tokio::test]
async fn spec_workarea_007_a_change_is_made_as_its_caller_under_its_request() {
    let library = Answers::arranging(NotArranged::Lost);
    let gateway = Gateway::over(library.clone());
    gateway
        .asked_by("ben", "folders.create", changing("folders.create", ABSENT))
        .await;
    let asked = library.asked.lock().unwrap().clone();
    assert_eq!(asked.len(), 1);
    assert_eq!(asked[0].organization_id.as_str(), "org");
    assert_eq!(asked[0].principal_id.as_str(), "ben");
    assert_eq!(asked[0].surface_id, "credential-ben");
    assert_eq!(asked[0].action_id, "change");
    assert_eq!(asked[0].person, None);

    let (gateway, _) = real();
    let trips = gateway.made("Trips", json!({})).await;
    let theirs = gateway
        .asked_by("ben", "folders.delete", changing("folders.delete", &trips))
        .await;
    assert_eq!(refused(theirs), ("folder_not_found", Happened::No));
}
