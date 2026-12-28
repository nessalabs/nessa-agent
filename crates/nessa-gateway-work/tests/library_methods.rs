use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use nessa_agent_ports::agent_execution::sessions::{ArtifactId, ArtifactName};
use nessa_artifacts::application::{Arranged, Artifact, ArtifactStore, ChatLink};
use nessa_artifacts::domain::Place;
use nessa_artifacts::infrastructure::{MemoryBytes, MemoryRecords};
use nessa_chat_artifacts::{
    ArtifactChatRow, ArtifactChatsPage, ArtifactReach, CommentReader, LibraryAsk, LibraryChange,
    LibraryPage,
};
use nessa_conversation::application::{
    ConversationCaller, ConversationLimits, ConversationService, ConversationWiring,
};
use nessa_conversation_stores::conversation_test_support::{
    artifact_store_wiring, fixture_with_wiring,
};
use nessa_gateway_frame::testing::{connected, person, KeptEnds, StandInGate, StandInWire, Told};
use nessa_gateway_frame::{Caller, LaneSizes, Lanes, WayIn};
use nessa_gateway_frame_core::Happened;
use nessa_gateway_work::artifacts::{
    ArtifactRule, Artifacts, ArtifactsArea, Failed, ServiceArtifacts,
};
use nessa_gateway_work::folders::LibraryDoor;
use nessa_product_values::SharedRefusal;
use nessa_session_view::domain::ConversationId;
use serde_json::{json, Value};

const ARTIFACT: &str = "0123456789abcdef0123456789abcdef";
const CHAT: &str = "00000000-0000-4000-8000-000000000001";
const STORE: &str = "unavailable";
const METHODS: [&str; 9] = [
    "artifacts.list",
    "artifacts.markOpened",
    "artifacts.listSessions",
    "artifacts.createBlank",
    "artifacts.rename",
    "artifacts.move",
    "artifacts.delete",
    "artifacts.linkSession",
    "artifacts.unlinkSession",
];

struct Door(Result<(), SharedRefusal>);

#[async_trait]
impl LibraryDoor for Door {
    async fn open(&self, _: &Caller) -> Result<(), SharedRefusal> {
        self.0
    }
}

struct Gateway(WayIn<StandInWire>, Option<ConversationService>);

impl Gateway {
    fn behind(door: Result<(), SharedRefusal>, artifacts: Option<Arc<dyn Artifacts>>) -> Self {
        let area = ArtifactsArea {
            door: Arc::new(Door(door)),
            artifacts,
        };
        Self(WayIn::new(area.routes(), StandInWire::default()), None)
    }

    fn real() -> Self {
        let store = ArtifactStore::new(
            Arc::new(MemoryRecords::default()),
            Arc::new(MemoryBytes::default()),
        );
        let (chat_parts, built_artifacts) = artifact_store_wiring(store);
        let (service, ..) = fixture_with_wiring(
            ConversationLimits::default(),
            ConversationWiring {
                chat_parts: Some(chat_parts),
                ..ConversationWiring::default()
            },
        );
        let mut gateway = Self::behind(
            Ok(()),
            Some(Arc::new(ServiceArtifacts(built_artifacts.get()))),
        );
        gateway.1 = Some(service);
        gateway
    }

    async fn asked(&self, method: &str, params: Value) -> Told {
        let ends = Arc::new(KeptEnds::default());
        let request = self
            .0
            .request(
                method,
                "frame".into(),
                params,
                connected(person("ann", "org")),
                ends,
            )
            .expect("the area has the method");
        let lanes = Lanes::new(LaneSizes {
            requests: 1,
            controls: 1,
            record_reads: 1,
            upload_begins: 1,
            artifact_reads: 1,
            change_reads: 1,
            deletions: 1,
        });
        let admitted = self.0.admit(&lanes, request).expect("the lanes are free");
        self.0.answer(admitted, &StandInGate::default()).await
    }

    async fn answer(&self, method: &str, params: Value) -> Value {
        match self.asked(method, params).await {
            Told::Answer(answer) => answer,
            Told::Refusal(refusal) => panic!("{method} was refused: {refusal:?}"),
        }
    }

    async fn refusal(&self, method: &str, params: Value) -> (&'static str, Happened) {
        match self.asked(method, params).await {
            Told::Refusal(refusal) => (refusal.code, refusal.happened),
            Told::Answer(answer) => panic!("{method} was answered: {answer}"),
        }
    }
}

fn params(method: &str) -> Value {
    match method {
        "artifacts.list" => json!({"sort": "newest"}),
        "artifacts.markOpened" | "artifacts.listSessions" => json!({"artifactId": ARTIFACT}),
        "artifacts.createBlank" => json!({"requestId": "change", "name": "Plan.md", "place": {}}),
        "artifacts.rename" => json!({
            "requestId": "change", "artifactId": ARTIFACT, "ifName": "Plan.md",
            "name": "Trip.md"
        }),
        "artifacts.move" => json!({"requestId": "change", "artifactId": ARTIFACT, "place": {}}),
        "artifacts.delete" => json!({"requestId": "change", "artifactId": ARTIFACT}),
        _ => json!({"requestId": "change", "artifactId": ARTIFACT, "sessionId": CHAT}),
    }
}

struct StandIn {
    fails: Option<Failed>,
    asked: Mutex<Vec<ConversationCaller>>,
    reached: Mutex<Vec<ArtifactReach>>,
}

impl StandIn {
    fn new(fails: Option<Failed>) -> Arc<Self> {
        Arc::new(Self {
            fails,
            asked: Mutex::default(),
            reached: Mutex::default(),
        })
    }

    fn answer<T>(&self, by: ConversationCaller, answer: T) -> Result<T, Failed> {
        self.asked.lock().unwrap().push(by);
        self.fails.map_or(Ok(answer), Err)
    }

    fn refuse<T>(&self, by: ConversationCaller) -> Result<T, Failed> {
        self.asked.lock().unwrap().push(by);
        Err(self.fails.expect("only refusals are asked of the stand-in"))
    }
}

#[async_trait]
impl Artifacts for StandIn {
    async fn library(
        &self,
        reader: ConversationCaller,
        _: LibraryAsk,
    ) -> Result<LibraryPage, Failed> {
        self.refuse(reader)
    }

    async fn opened(
        &self,
        reader: ConversationCaller,
        reach: ArtifactReach,
        _: ArtifactId,
    ) -> Result<bool, Failed> {
        self.reached.lock().unwrap().push(reach);
        self.answer(reader, true)
    }

    async fn chats(
        &self,
        reader: ConversationCaller,
        _: ArtifactId,
        after: Option<ConversationId>,
    ) -> Result<ArtifactChatsPage, Failed> {
        let chat = ConversationId::new(CHAT).unwrap();
        let rows = vec![ArtifactChatRow {
            link: ChatLink {
                conversation: chat,
                name: Some(ArtifactName::new("Plan.md").unwrap()),
                linked_at_ms: 7,
            },
            made: true,
            title: Some("A chat".into()),
        }];
        self.answer(reader, ArtifactChatsPage { rows, next: after })
    }

    async fn create(
        &self,
        by: ConversationCaller,
        _: ArtifactName,
        _: Place,
    ) -> Result<Artifact, Failed> {
        self.refuse(by)
    }

    async fn arrange(&self, by: ConversationCaller, _: LibraryChange) -> Result<Arranged, Failed> {
        self.refuse(by)
    }

    async fn delete(&self, by: ConversationCaller, _: ArtifactId) -> Result<(), Failed> {
        self.answer(by, ())
    }

    async fn link(
        &self,
        by: ConversationCaller,
        _: ArtifactId,
        _: ConversationId,
    ) -> Result<bool, Failed> {
        self.answer(by, true)
    }

    async fn unlink(
        &self,
        by: ConversationCaller,
        _: ArtifactId,
        _: ConversationId,
    ) -> Result<bool, Failed> {
        self.answer(by, false)
    }
}

#[tokio::test]
async fn spec_workarea_021_an_artifact_is_made_listed_arranged_and_deleted() {
    let gateway = Gateway::real();
    let made = gateway
        .answer("artifacts.createBlank", params("artifacts.createBlank"))
        .await;
    let id = made["artifactId"].clone();
    assert_eq!(
        made,
        json!({"requestId": "change", "artifactId": id, "name": "Plan.md", "place": {}, "revision": 1})
    );
    let listed = gateway
        .answer("artifacts.list", json!({"sort": "newest"}))
        .await;
    assert_eq!(listed["items"][0]["artifactId"], id);
    assert_eq!(listed["items"][0]["name"], "Plan.md");
    assert_eq!(
        gateway
            .answer("artifacts.markOpened", json!({"artifactId": id}))
            .await,
        json!({"marked": true})
    );
    assert_eq!(
        gateway
            .answer("artifacts.listSessions", json!({"artifactId": id}))
            .await,
        json!({"artifactId": id, "items": []})
    );
    let rename = json!({
        "requestId": "rename", "artifactId": id, "ifName": "Plan.md", "name": "Trip.md"
    });
    assert_eq!(
        gateway.answer("artifacts.rename", rename).await,
        json!({"requestId": "rename", "artifactId": id, "name": "Trip.md", "place": {}, "revision": 2})
    );
    let stale = json!({
        "requestId": "again", "artifactId": id, "ifName": "Plan.md", "name": "Other.md"
    });
    assert_eq!(
        gateway.refusal("artifacts.rename", stale).await,
        ("revision_moved", Happened::No)
    );
    let to = json!({"requestId": "move", "artifactId": id, "place": {"folderId": ARTIFACT}});
    assert_eq!(
        gateway.refusal("artifacts.move", to).await,
        ("folder_not_found", Happened::No)
    );
    let delete = json!({"requestId": "delete", "artifactId": id});
    assert_eq!(
        gateway.answer("artifacts.delete", delete).await,
        json!({"requestId": "delete", "applied": true})
    );
    let listed = gateway
        .answer("artifacts.list", json!({"sort": "newest"}))
        .await;
    assert_eq!(listed["items"], json!([]));
}

#[tokio::test]
async fn spec_workarea_021_a_chat_is_linked_unlinked_and_told() {
    let stand_in = StandIn::new(None);
    let gateway = Gateway::behind(Ok(()), Some(stand_in.clone()));
    assert_eq!(
        gateway
            .answer("artifacts.linkSession", params("artifacts.linkSession"))
            .await,
        json!({"requestId": "change", "applied": true})
    );
    assert_eq!(
        gateway
            .answer("artifacts.unlinkSession", params("artifacts.unlinkSession"))
            .await,
        json!({"requestId": "change", "applied": false})
    );
    assert_eq!(
        gateway
            .answer(
                "artifacts.listSessions",
                json!({"artifactId": ARTIFACT, "after": CHAT})
            )
            .await,
        json!({
            "artifactId": ARTIFACT,
            "items": [{"sessionId": CHAT, "title": "A chat", "made": true, "linkedAtMs": 7}],
            "next": CHAT
        })
    );
    let in_a_chat = json!({"artifactId": ARTIFACT, "sessionId": CHAT});
    for params in [in_a_chat, params("artifacts.markOpened")] {
        gateway.answer("artifacts.markOpened", params).await;
    }
    let chat = ConversationId::new(CHAT).unwrap();
    assert_eq!(
        *stand_in.reached.lock().unwrap(),
        [
            ArtifactReach::Chat(chat, CommentReader::Checked),
            ArtifactReach::Artifact
        ]
    );
    let asked = stand_in.asked.lock().unwrap();
    let ids: Vec<&str> = asked.iter().map(|by| by.action_id.as_str()).collect();
    assert_eq!(ids, ["change", "change", "frame", "frame", "frame"]);
    for by in asked.iter() {
        assert_eq!(by.principal_id.as_str(), "ann");
        assert_eq!(by.organization_id.as_str(), "org");
    }
}

#[tokio::test]
async fn spec_workarea_022_each_method_names_what_it_was_refused_for() {
    use ArtifactRule as Rule;
    let gone = "artifact_not_found";
    let no_chat = "session_not_found";
    let reused = (Rule::RequestReused, "request_reused");
    let place = [
        (Rule::ArtifactNotFound, gone),
        (Rule::FolderNotFound, "folder_not_found"),
        (Rule::ProjectNotFound, "project_not_found"),
        (Rule::OtherOwner, "different_owner"),
        reused,
    ];
    let of_a_chat = [
        (Rule::ArtifactNotFound, gone),
        (Rule::ChatNotFound, no_chat),
        reused,
    ];
    let told: [(&str, Vec<(Rule, &str)>); 9] = [
        ("artifacts.list", vec![]),
        (
            "artifacts.markOpened",
            vec![
                (Rule::ArtifactNotFound, gone),
                (Rule::ChatNotFound, no_chat),
            ],
        ),
        (
            "artifacts.listSessions",
            vec![(Rule::ArtifactNotFound, gone)],
        ),
        (
            "artifacts.createBlank",
            [&place[..], &[(Rule::StorageFull, "artifact_storage_full")]].concat(),
        ),
        (
            "artifacts.rename",
            vec![
                (Rule::ArtifactNotFound, gone),
                (Rule::NameMoved, "revision_moved"),
                (Rule::KindChanged, "type_changed"),
                reused,
            ],
        ),
        ("artifacts.move", place.to_vec()),
        (
            "artifacts.delete",
            vec![(Rule::ArtifactNotFound, gone), (Rule::ChatNotFound, gone)],
        ),
        (
            "artifacts.linkSession",
            [&of_a_chat[..], &[(Rule::LinksFull, "link_limit_reached")]].concat(),
        ),
        ("artifacts.unlinkSession", of_a_chat.to_vec()),
    ];
    for (method, rules) in told {
        for rule in [
            Rule::ArtifactNotFound,
            Rule::ChatNotFound,
            Rule::FolderNotFound,
            Rule::ProjectNotFound,
            Rule::NameMoved,
            Rule::OtherOwner,
            Rule::KindChanged,
            Rule::StorageFull,
            Rule::LinksFull,
            Rule::RequestReused,
            Rule::NoneKept,
            Rule::Malformed,
        ] {
            let gateway = Gateway::behind(Ok(()), Some(StandIn::new(Some(Failed::Refused(rule)))));
            let lost = match method {
                "artifacts.list" | "artifacts.markOpened" => "unavailable",
                _ => STORE,
            };
            let code = match rule {
                Rule::Malformed => "invalid_request",
                Rule::NoneKept => "not_supported",
                rule => rules
                    .iter()
                    .find(|(told, _)| *told == rule)
                    .map_or(lost, |(_, code)| *code),
            };
            assert_eq!(
                gateway.refusal(method, params(method)).await,
                (code, Happened::No),
                "{method} {rule:?}"
            );
        }
    }
}

#[tokio::test]
async fn spec_workarea_022_a_change_whose_end_was_lost_may_have_happened() {
    let gateway = Gateway::behind(Ok(()), Some(StandIn::new(Some(Failed::Lost))));
    for method in METHODS {
        let expected = match method {
            "artifacts.list" => ("unavailable", Happened::No),
            "artifacts.markOpened" => ("unavailable", Happened::Unknown),
            "artifacts.listSessions" => (STORE, Happened::No),
            _ => (STORE, Happened::Unknown),
        };
        assert_eq!(
            gateway.refusal(method, params(method)).await,
            expected,
            "{method}"
        );
    }
}

#[tokio::test]
async fn spec_workarea_022_a_bad_request_reaches_no_artifact() {
    let stand_in = StandIn::new(None);
    let gateway = Gateway::behind(Ok(()), Some(stand_in.clone()));
    let with = |method: &str, field: &str, value: Value| {
        let mut params = params(method);
        params[field] = value;
        params
    };
    for (method, field, value) in [
        ("artifacts.list", "limit", json!(0)),
        ("artifacts.list", "app", json!("Not An App")),
        ("artifacts.markOpened", "artifactId", json!("short")),
        ("artifacts.markOpened", "sessionId", json!("short")),
        ("artifacts.listSessions", "artifactId", json!("short")),
        ("artifacts.listSessions", "cursor", json!("short")),
        ("artifacts.createBlank", "name", json!("a/b.md")),
        (
            "artifacts.createBlank",
            "place",
            json!({"folderId": "short"}),
        ),
        ("artifacts.rename", "ifName", json!("")),
        ("artifacts.rename", "name", json!("a\nb")),
        ("artifacts.rename", "artifactId", json!("short")),
        ("artifacts.move", "artifactId", json!("short")),
        ("artifacts.move", "place", json!({"folderId": "short"})),
        ("artifacts.delete", "artifactId", json!("short")),
        ("artifacts.linkSession", "artifactId", json!("short")),
        ("artifacts.linkSession", "sessionId", json!("short")),
        ("artifacts.unlinkSession", "artifactId", json!("short")),
        ("artifacts.unlinkSession", "sessionId", json!("short")),
    ] {
        assert_eq!(
            gateway.refusal(method, with(method, field, value)).await,
            ("invalid_request", Happened::No),
            "{method} {field}"
        );
    }
    assert!(stand_in.asked.lock().unwrap().is_empty());
}

#[tokio::test]
async fn spec_workarea_023_a_closed_door_and_a_gateway_without_chats_refuse_every_method() {
    for refusal in [SharedRefusal::NotAllowed, SharedRefusal::Unavailable] {
        let stand_in = StandIn::new(None);
        let gateway = Gateway::behind(Err(refusal), Some(stand_in.clone()));
        for method in METHODS {
            assert_eq!(
                gateway.refusal(method, params(method)).await,
                (
                    nessa_product_values::ErrorCode::code(&refusal),
                    Happened::No
                ),
                "{method}"
            );
        }
        assert!(stand_in.asked.lock().unwrap().is_empty());
    }
    let gateway = Gateway::behind(Ok(()), None);
    for method in METHODS {
        assert_eq!(
            gateway.refusal(method, params(method)).await,
            ("not_supported", Happened::No),
            "{method}"
        );
    }
}
