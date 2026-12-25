use std::sync::Arc;
use std::time::Duration;

use base64::{engine::general_purpose::STANDARD, Engine};
use nessa_auth::domain::PrincipalId;
use nessa_contract_cloud::methods::DocsJoin;
use nessa_docs::application::{AccessAsk, DocMerge, DocPorts, LiveDocs, MAX_KEPT_NUMBERS};
use nessa_docs::domain::{DocId, PersonId, WriterId};
use nessa_docs::infrastructure::YrsMerge;
use nessa_docs::stand_ins::{ManualClock, MemoryAccess, MemoryDocLog, MemoryVersions};
use nessa_docs_core::edits::Splice;
use nessa_gateway_frame::testing::{admitted_on, ask, connected, Happened, StandInConnection};
use nessa_gateway_frame::{AdmittedAs, Connected, ConnectionIds, OnConnection, UntilItEnds};
use nessa_product_values::SharedRefusal;
use nessa_types::app_identity::ExtensionAppId;
use serde_json::{json, Value};

use super::front::{signed_in, Front, Shut, ORGANIZATION};
use crate::live_docs::{DocHub, PersonKeys, PIECE_BYTES};
use crate::DocsArea;

const ARTIFACT: &str = "00000000000000000000000000000001";

struct Window {
    front: Arc<Front>,
    connection: StandInConnection,
    connected: Connected,
    _open: UntilItEnds,
}

impl Window {
    fn on(front: &Arc<Front>, ids: &ConnectionIds) -> Self {
        let connection = StandInConnection::with_room_for(16, ids);
        let opened = connection.opened("person", ORGANIZATION);
        Self {
            front: front.clone(),
            connected: Connected {
                connection: connection.id(),
                ..connected(signed_in("person"))
            },
            _open: front.documents.opened(opened),
            connection,
        }
    }
}

async fn answer(window: &mut Window, method: &str, params: Value) -> Value {
    let connected = window.connected.clone();
    window.front.answers_on(connected, method, params).await
}

async fn event(window: &mut Window, name: &str) -> Value {
    let told = async {
        loop {
            match window.connection.write() {
                Some(event) if event.name == name => return event.payload,
                Some(_) => {}
                None => tokio::time::sleep(Duration::from_millis(5)).await,
            }
        }
    };
    let told = tokio::time::timeout(Duration::from_secs(10), told).await;
    told.unwrap_or_else(|_| panic!("{name} was not told"))
}

fn a_document_for(person: &PersonId) -> DocHub {
    let doc = DocId::new(ARTIFACT);
    let versions = MemoryVersions::new(200);
    versions.publish(&doc, "plan");
    let access = MemoryAccess::default();
    access.allow(&doc, person, Some(AccessAsk::Write));
    let docs = Arc::new(LiveDocs::new(DocPorts {
        merge: Arc::new(YrsMerge),
        log: Arc::new(MemoryDocLog::default()),
        versions: Arc::new(versions),
        access: Arc::new(access),
        clock: Arc::new(ManualClock::default()),
        document_bytes: 1 << 20,
    }));
    DocHub::new(docs, None).with_person_keys(PersonKeys::new(b"root"))
}

fn the_person() -> PersonId {
    PersonId::new(signed_in("person").context().principal_id().as_str())
}

#[tokio::test]
async fn spec_livedoc_014_through_the_methods() {
    let person = the_person();
    let hub = a_document_for(&person);
    let front = Arc::new(Front::with_documents(hub));
    let ids = ConnectionIds::default();
    let (mut one, mut two) = (Window::on(&front, &ids), Window::on(&front, &ids));

    let missing = json!({"artifactId": "00000000000000000000000000000002"});
    let missing = answer(&mut one, "docs.join", missing).await;
    assert_eq!(missing["error"]["code"], "artifact_not_found");
    let one_key = answer(&mut one, "docs.getPersonKey", json!({})).await;
    let two_key = answer(&mut two, "docs.getPersonKey", json!({})).await;
    let read = |answer: &Value| STANDARD.decode(answer["payload"]["key"].as_str().unwrap());
    assert_eq!(read(&one_key).unwrap().len(), 32);
    assert_eq!(read(&one_key), read(&two_key));
    let kept = json!({"artifactId": ARTIFACT, "numbers": 2});
    let kept = answer(&mut one, "docs.keep", kept).await;
    assert_eq!(kept["payload"]["canWrite"], true);
    assert_eq!(kept["payload"]["writers"].as_array().unwrap().len(), 2);
    for (numbers, allowed) in [(MAX_KEPT_NUMBERS, true), (MAX_KEPT_NUMBERS + 1, false)] {
        let many = json!({"artifactId": ARTIFACT, "numbers": numbers});
        assert_eq!(answer(&mut one, "docs.keep", many).await["ok"], allowed);
    }
    let strange = json!({"artifactId": "00000000000000000000000000000002", "numbers": 2});
    let strange = answer(&mut one, "docs.keep", strange).await;
    assert_eq!(strange["error"]["code"], "artifact_not_found");
    let mut windows = Vec::new();
    for peer in [&mut one, &mut two] {
        let joined = answer(peer, "docs.join", json!({"artifactId": ARTIFACT})).await;
        let joined = &joined["payload"];
        assert_eq!(
            (&joined["canWrite"], &joined["parts"]),
            (&json!(true), &json!(1))
        );
        let writer = u32::try_from(joined["writerId"].as_u64().unwrap()).unwrap();
        let mut copy = YrsMerge.open(WriterId::new(writer)).unwrap();
        let live = joined["liveId"].clone();
        let part = answer(peer, "docs.getPart", json!({"liveId": live, "part": 0})).await;
        let part = part["payload"]["data"].as_str().unwrap();
        copy.merge(&STANDARD.decode(part).unwrap()).unwrap();
        assert_eq!(copy.text(), "plan");
        windows.push((live, copy));
    }
    let here = event(&mut one, "docs.presenceChanged").await;
    assert_eq!(
        (&here["liveId"], &here["here"]),
        (&windows[0].0, &json!(true))
    );

    let typed = Splice {
        at: 4,
        delete: 0,
        insert: " B".into(),
    };
    let change = windows[0].1.splice(&[typed]).unwrap().unwrap();
    let live = windows[0].0.clone();
    let change = json!({"liveId": live, "data": STANDARD.encode(change), "piece": 0});
    let saved = answer(&mut one, "docs.change", change).await;
    let changed = event(&mut two, "docs.changed").await;
    assert_eq!(changed["seq"], saved["payload"]["seq"]);
    assert_eq!(changed["by"]["person"], person.as_str());
    let data = STANDARD.decode(changed["data"].as_str().unwrap()).unwrap();
    windows[1].1.merge(&data).unwrap();
    assert_eq!(windows[1].1.text(), "plan B");

    let done = answer(
        &mut two,
        "docs.saveVersion",
        json!({"liveId": windows[1].0}),
    )
    .await;
    assert_eq!(done["payload"]["version"], 2);
    let bad = json!({"liveId": live, "data": "////", "piece": 0});
    let bad = answer(&mut one, "docs.change", bad).await;
    assert_eq!(
        bad["error"],
        json!({"code": "invalid_change", "applied": "unknown"})
    );
    let long = STANDARD.encode(vec![0; PIECE_BYTES + 1]);
    let long = json!({"liveId": live, "data": long, "piece": 0});
    let long = answer(&mut one, "docs.change", long).await;
    assert_eq!(long["error"]["code"], "invalid_request");
    let left = answer(&mut one, "docs.leave", json!({"liveId": live})).await;
    assert_eq!(left["ok"], true);
    let gone = event(&mut two, "docs.presenceChanged").await;
    assert_eq!(gone["here"], false);
    let ended = json!({"liveId": live, "data": "AA=="});
    let ended = answer(&mut one, "docs.setPresence", ended).await;
    assert_eq!(ended["error"]["code"], "live_ended");
}

#[tokio::test]
async fn an_app_opens_no_live_document() {
    let front = Arc::new(Front::with_documents(a_document_for(&the_person())));
    let window = Window::on(&front, &ConnectionIds::default());
    let as_app = AdmittedAs::App {
        app: ExtensionAppId::new("app_00000000000000000000000000000001").unwrap(),
        person: PrincipalId::new("person").unwrap(),
        project: None,
    };
    let app = admitted_on(&window.connection, signed_in("person"), as_app);
    let joins = json!({"artifactId": ARTIFACT});
    let refused = ask::<DocsJoin>(&*front.documents, &app, joins).await;
    let (happened, code, _) = refused.unwrap_err();
    assert_eq!((happened, code), (Happened::Nothing, "not_supported"));
}

#[test]
fn spec_livedoc_022_the_protocol_says_the_same_limit() {
    let protocol: Value =
        serde_json::from_str(include_str!("../../../../protocol/product/v1.json")).unwrap();
    let kinds = &protocol["$defs"];
    for limit in [
        &kinds["DocsKeepParams"]["properties"]["numbers"]["maximum"],
        &kinds["DocsKeepResult"]["properties"]["writers"]["maxItems"],
    ] {
        assert_eq!(limit, MAX_KEPT_NUMBERS);
    }
}

#[tokio::test]
async fn a_person_the_library_is_shut_to_reaches_no_document() {
    let front = Front {
        documents: DocsArea::new(None, Arc::new(Shut(SharedRefusal::NotAllowed))),
        ..Front::default()
    };
    let live = "00000000000000000000000000000001";
    for (method, params) in [
        ("docs.join", json!({"artifactId": ARTIFACT})),
        ("docs.keep", json!({"artifactId": ARTIFACT, "numbers": 1})),
        ("docs.getPersonKey", json!({})),
        ("docs.getPart", json!({"liveId": live, "part": 0})),
        (
            "docs.change",
            json!({"liveId": live, "data": "AAAA", "piece": 0}),
        ),
        ("docs.setPresence", json!({"liveId": live, "data": "AAAA"})),
        ("docs.saveVersion", json!({"liveId": live})),
        ("docs.leave", json!({"liveId": live})),
    ] {
        let refused = front.answers(&signed_in("person"), method, params).await;
        assert_eq!(
            refused["error"],
            json!({"code": "not_allowed", "applied": "no"})
        );
    }
}

#[tokio::test]
async fn a_gateway_without_live_documents_says_so() {
    let front = Front::default();
    let refused = front
        .answers(&signed_in("person"), "docs.getPersonKey", json!({}))
        .await;
    assert_eq!(refused["error"]["code"], "not_supported");
}
