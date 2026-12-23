use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use nessa_artifacts::application::{Arranged, ArtifactStore};
use nessa_artifacts::infrastructure::{
    Faults, FaultyRecords, Gate, MemoryBytes, MemoryRecords, RecordsFault,
};
use nessa_conversation::application::{
    ConversationCaller, ConversationLimits, ConversationService, FoldersPage, LibraryChange,
};
use nessa_conversation::conversation_test_support::{bind_artifact_store, fixture};
use nessa_conversation::domain::ChannelId;
use nessa_gateway_frame::testing::{person, KeptEnds, StandInGate, StandInWire, Told};
use nessa_gateway_frame::{AdmittedAs, LaneSizes, Lanes, Refusal, WayIn};
use nessa_gateway_frame_core::Happened;
use nessa_gateway_work::folders::{
    FoldersArea, Library, LibraryRule, NotArranged, ServiceLibrary, Unread,
};
use serde_json::{json, Value};

const ABSENT: &str = "0123456789abcdef0123456789abcdef";
const STORE: &str = "library_storage_unavailable";
const CHANGES: [&str; 4] = [
    "folder.create",
    "folder.rename",
    "folder.move",
    "folder.delete",
];

struct Gateway {
    areas: WayIn<StandInWire>,
    admits: AdmittedAs,
}

impl Gateway {
    fn over(library: Arc<dyn Library>) -> Self {
        Self {
            areas: WayIn::new(FoldersArea { library }.routes(), StandInWire::default()),
            admits: AdmittedAs::Owner,
        }
    }

    async fn asked_by(&self, who: &str, method: &str, params: Value) -> Told {
        let ends = Arc::new(KeptEnds::default());
        let request = self
            .areas
            .request(method, "frame".into(), params, person(who, "org"), ends)
            .expect("the area has the method");
        let admitted = self
            .areas
            .admit(&lanes(), request)
            .expect("the lanes are free");
        let mut gate = StandInGate::default();
        gate.admits = Some(self.admits.clone());
        self.areas.answer(admitted, &gate).await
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
        let made = self.answer("folder.create", params).await;
        made["folder"]["folderId"].as_str().unwrap().to_owned()
    }

    async fn shown(&self) -> Vec<Value> {
        let page = self.answer("folder.list", json!({})).await;
        page["folders"].as_array().unwrap().clone()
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
        "folder.create" => json!({"requestId": "change", "name": "New", "place": {}}),
        "folder.rename" => {
            json!({"requestId": "change", "folderId": folder, "expectedName": "Trips", "name": "Travel"})
        }
        "folder.move" => json!({"requestId": "change", "folderId": folder, "place": {}}),
        _ => json!({"requestId": "change", "folderId": folder}),
    }
}

fn real() -> (Gateway, Faults<RecordsFault>) {
    let (service, ..) = fixture(ConversationLimits::default());
    let faults = Faults::default();
    let records = FaultyRecords::new(Arc::new(MemoryRecords::default()), faults.clone());
    let store = ArtifactStore::new(Arc::new(records), Arc::new(MemoryBytes::default()));
    bind_artifact_store(&service, store);
    (over(service), faults)
}

fn over(service: ConversationService) -> Gateway {
    Gateway::over(Arc::new(ServiceLibrary(service)))
}

struct Answers {
    arranges: NotArranged,
    asked: Mutex<Vec<ConversationCaller>>,
}

impl Answers {
    fn arranging(arranges: NotArranged) -> Arc<Self> {
        Arc::new(Self {
            arranges,
            asked: Mutex::default(),
        })
    }
}

#[async_trait]
impl Library for Answers {
    async fn folders(
        &self,
        reader: ConversationCaller,
        _: Option<ChannelId>,
        _: u64,
        _: usize,
    ) -> Result<FoldersPage, Unread> {
        self.asked.lock().unwrap().push(reader);
        Err(Unread)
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
            json!({"folderId": trips, "name": "Trips", "place": {}, "reach": "own", "change": 1}),
            json!({"folderId": paris, "name": "Paris", "place": {"folderId": trips}, "reach": "own", "change": 1}),
        ]
    );
    let renamed = json!({"requestId": "rename", "folderId": trips, "expectedName": "Trips", "name": "Travel"});
    assert_eq!(
        gateway.answer("folder.rename", renamed).await,
        json!({"requestId": "rename", "folder": {"folderId": trips, "name": "Travel", "place": {}, "change": 2}})
    );
    let moved = json!({"requestId": "move", "folderId": paris, "place": {}});
    assert_eq!(
        gateway.answer("folder.move", moved).await,
        json!({"requestId": "move", "folder": {"folderId": paris, "name": "Paris", "place": {}, "change": 2}})
    );
    let deleted = json!({"requestId": "delete", "folderId": trips});
    assert_eq!(
        gateway.answer("folder.delete", deleted).await,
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
    let first = gateway.answer("folder.list", json!({})).await;
    assert_eq!(first["folders"].as_array().unwrap().len(), 50);
    let rest = gateway
        .answer("folder.list", json!({"cursor": first["next"]}))
        .await;
    assert_eq!(rest["folders"][0]["name"], "folder 50");
    assert_eq!(rest.get("next"), None);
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
            "folder.create",
            json!({"name": "New", "place": {"folderId": ABSENT}}),
            "folder_not_found",
        ),
        (
            "folder.create",
            json!({"name": "New", "place": {"channelId": nowhere}}),
            "project_not_found",
        ),
        (
            "folder.create",
            json!({"name": "New", "place": {"folderId": inside}}),
            "library_limit_reached",
        ),
        (
            "folder.create",
            json!({"requestId": "make Trips", "name": "New", "place": {}}),
            "request_conflict",
        ),
        (
            "folder.rename",
            json!({"folderId": ABSENT, "expectedName": "Trips", "name": "New"}),
            "folder_not_found",
        ),
        (
            "folder.rename",
            json!({"folderId": trips, "expectedName": "Old", "name": "New"}),
            "stale_change",
        ),
        (
            "folder.rename",
            json!({"requestId": "make Trips", "folderId": trips, "expectedName": "Trips", "name": "New"}),
            "request_conflict",
        ),
        (
            "folder.move",
            json!({"folderId": ABSENT, "place": {}}),
            "folder_not_found",
        ),
        (
            "folder.move",
            json!({"folderId": paris, "place": {"folderId": ABSENT}}),
            "folder_not_found",
        ),
        (
            "folder.move",
            json!({"folderId": paris, "place": {"channelId": nowhere}}),
            "project_not_found",
        ),
        (
            "folder.move",
            json!({"folderId": trips, "place": {"folderId": paris}}),
            "folder_cycle",
        ),
        (
            "folder.move",
            json!({"folderId": paris, "place": {"folderId": inside}}),
            "library_limit_reached",
        ),
        (
            "folder.move",
            json!({"requestId": "make Trips", "folderId": paris, "place": {}}),
            "request_conflict",
        ),
        (
            "folder.delete",
            json!({"folderId": ABSENT}),
            "folder_not_found",
        ),
        (
            "folder.delete",
            json!({"requestId": "make Trips", "folderId": paris}),
            "request_conflict",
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
    let both = json!({"folderId": ABSENT, "channelId": "ch_abcdefghij"});
    for (method, field, bad) in [
        ("folder.create", "name", json!("a/b")),
        ("folder.create", "place", both.clone()),
        ("folder.rename", "folderId", json!("no folder")),
        ("folder.rename", "expectedName", json!("a/b")),
        ("folder.rename", "name", json!("")),
        ("folder.move", "folderId", json!("no folder")),
        ("folder.move", "place", both),
        ("folder.delete", "folderId", json!("no folder")),
        ("folder.list", "cursor", json!("0")),
        ("folder.list", "cursor", json!("next")),
        ("folder.list", "channelId", json!("no project")),
    ] {
        let mut params = match method {
            "folder.list" => json!({}),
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
            [STORE, "stale_change", STORE, STORE],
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
        (LibraryRule::RequestReused, ["request_conflict"; 4]),
        (LibraryRule::Malformed, ["invalid_request"; 4]),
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
        let reads = if method == "folder.create" { 1 } else { 2 };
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
        gateway.refusal("folder.list", json!({})).await,
        (STORE, Happened::No)
    );
    let (without_a_library, ..) = fixture(ConversationLimits::default());
    let gateway = over(without_a_library);
    assert_eq!(
        gateway.refusal("folder.list", json!({})).await,
        (STORE, Happened::No)
    );
}

#[tokio::test]
async fn spec_workarea_007_only_the_person_themselves_reaches_the_library() {
    let library = Answers::arranging(NotArranged::Lost);
    let mut gateway = Gateway::over(library.clone());
    for admits in [
        AdmittedAs::Grant {
            receiver: "phone".into(),
            policy_revision: 1,
        },
        AdmittedAs::Share {
            person: "ben".into(),
        },
    ] {
        gateway.admits = admits;
        for method in CHANGES.into_iter().chain(["folder.list"]) {
            let params = match method {
                "folder.list" => json!({}),
                _ => changing(method, ABSENT),
            };
            assert_eq!(
                gateway.refusal(method, params).await,
                ("forbidden", Happened::No),
                "{method}"
            );
        }
    }
    assert!(library.asked.lock().unwrap().is_empty());
}

#[tokio::test]
async fn spec_workarea_007_a_change_is_made_as_its_caller_under_its_request() {
    let library = Answers::arranging(NotArranged::Lost);
    let gateway = Gateway::over(library.clone());
    gateway
        .asked_by("ben", "folder.create", changing("folder.create", ABSENT))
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
        .asked_by("ben", "folder.delete", changing("folder.delete", &trips))
        .await;
    assert_eq!(refused(theirs), ("folder_not_found", Happened::No));
}
