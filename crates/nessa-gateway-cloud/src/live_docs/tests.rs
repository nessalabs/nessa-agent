use super::{DocDesk, DocHub, DocOwner, DocSignals, PersonKeys, PIECE_BYTES};
use base64::{engine::general_purpose::STANDARD, Engine};
use nessa_auth_ports::{
    application::{
        people_admin::{PersonAdmin, PersonAdminError, PersonRenameRequest},
        ports::PortFuture,
    },
    domain::{AppNamespace, OrganizationId, PersonName, PrincipalId},
};
use nessa_docs::application::{
    AccessAsk, DocMerge, DocPorts, LiveDocs, MergedDoc, NewText, OutsidePresence, Piece, Save,
};
use nessa_docs::domain::{
    Author, AuthorKind, Caller, DocId, DocRefusal, PersonId, Request, RequestId, WriterId,
};
use nessa_docs::infrastructure::YrsMerge;
use nessa_docs::stand_ins::{ManualClock, MemoryAccess, MemoryDocLog, MemoryVersions};
use nessa_docs_core::admission::{MAX_JOINED, MAX_UNREAD_BYTES};
use nessa_docs_core::edits::{Splice, TextEdit};
use serde_json::Value;
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

const DOC: &str = "doc-1";

struct World {
    docs: Arc<LiveDocs>,
    versions: MemoryVersions,
    access: MemoryAccess,
}

fn world(text: &str) -> World {
    let versions = MemoryVersions::new(200);
    versions.publish(&DocId::new(DOC), text);
    let access = MemoryAccess::default();
    for name in ["ana", "ben"] {
        access.allow(
            &DocId::new(DOC),
            &PersonId::new(name),
            Some(AccessAsk::Write),
        );
    }
    let ports = DocPorts {
        merge: Arc::new(YrsMerge),
        log: Arc::new(MemoryDocLog::default()),
        versions: Arc::new(versions.clone()),
        access: Arc::new(access.clone()),
        clock: Arc::new(ManualClock::default()),
        document_bytes: 1 << 20,
    };
    World {
        docs: Arc::new(LiveDocs::new(ports)),
        versions,
        access,
    }
}

impl World {
    fn connect(&self, name: &str) -> (DocDesk, DocSignals) {
        self.connect_with(name, None)
    }

    fn connect_with(
        &self,
        name: &str,
        people: Option<Arc<dyn PersonAdmin>>,
    ) -> (DocDesk, DocSignals) {
        DocHub::new(self.docs.clone(), people).connect(DocOwner {
            organization: OrganizationId::new("org").unwrap(),
            principal: PrincipalId::new(name).unwrap(),
            app: AppNamespace::DEFAULT,
            surface: "desktop".into(),
        })
    }

    async fn window(&self, name: &str) -> Window {
        let (desk, signals) = self.connect(name);
        let joined = desk.join(DOC, None).await.unwrap();
        let mut copy = YrsMerge.open(WriterId::new(joined.writer)).unwrap();
        let parts = (0..joined.parts).flat_map(|part| {
            let read = desk.part(&joined.live_id, part).unwrap();
            read.unwrap()
        });
        copy.merge(&parts.collect::<Vec<u8>>()).unwrap();
        Window {
            desk,
            signals,
            live_id: joined.live_id,
            copy,
            pending: Vec::new(),
        }
    }
}

struct Window {
    desk: DocDesk,
    signals: DocSignals,
    live_id: String,
    copy: Box<dyn MergedDoc>,
    pending: Vec<u8>,
}

impl Window {
    async fn told(&mut self) -> (&'static str, Value) {
        let signal = self.signals.recv().await.unwrap();
        assert_eq!(signal.payload["liveId"], self.live_id.as_str());
        (signal.name, signal.payload)
    }

    async fn changed(&mut self) -> Value {
        loop {
            let (name, payload) = self.told().await;
            if name != "docs.changed" {
                continue;
            }
            let data = payload["data"].as_str().unwrap();
            let data = STANDARD.decode(data).unwrap();
            assert!(data.len() <= PIECE_BYTES);
            self.pending.extend(data);
            if payload.get("more").is_none() {
                self.copy.merge(&std::mem::take(&mut self.pending)).unwrap();
                return payload;
            }
        }
    }

    async fn types(&mut self, at: usize, text: &str) -> Option<u64> {
        let splice = Splice {
            at,
            delete: 0,
            insert: text.into(),
        };
        let change = self.copy.splice(&[splice]).unwrap().unwrap();
        let count = change.len().div_ceil(PIECE_BYTES);
        let mut seq = None;
        for (at, data) in change.chunks(PIECE_BYTES).enumerate() {
            let piece = Piece {
                at: u32::try_from(at).unwrap(),
                data,
                more: at + 1 < count,
            };
            seq = self.desk.change(&self.live_id, piece).await.unwrap();
        }
        seq
    }
}

#[tokio::test]
async fn spec_livedoc_014_two_windows_and_an_agent() {
    let long = "é".repeat(2 * PIECE_BYTES);
    let world = world(&long);
    let mut ana = world.window("ana").await;
    let mut ben = world.window("ben").await;
    let (name, here) = ana.told().await;
    assert_eq!(
        (name, &here["here"]),
        ("docs.presenceChanged", &Value::Bool(true))
    );
    assert_eq!(here["by"]["person"], "ben");
    assert_eq!(here["by"]["name"], "Someone");

    let pasted = "p".repeat(3 * PIECE_BYTES);
    let seq = ana.types(0, &pasted).await;
    let seen = ben.changed().await;
    assert_eq!(
        (seen["seq"].as_u64(), &seen["by"]["kind"]),
        (seq, &"person".into())
    );
    let edit = Save {
        author: Author {
            kind: AuthorKind::Agent {
                lease: "lease".into(),
                turn: None,
            },
            person: PersonId::new("ana"),
            surface: "agent".into(),
        },
        request: Request {
            id: RequestId::new("r1"),
            ask: "cut".into(),
        },
        new: NewText::Edits(vec![TextEdit {
            old: format!("p{long}"),
            new: "!".into(),
        }]),
        thread: None,
    };
    world.docs.save(&DocId::new(DOC), &edit).await.unwrap();
    for window in [&mut ana, &mut ben] {
        let seen = window.changed().await;
        assert_eq!(seen["by"]["kind"], "agent");
        assert_eq!(window.copy.text(), format!("{}!", &pasted[1..]));
    }
    ben.types(0, "x").await;
    ana.changed().await;
    assert_eq!(ana.copy.text(), ben.copy.text());
    assert_eq!(ben.desk.done(&ben.live_id).await, Ok(4));
    let newest = world.versions.texts(&DocId::new(DOC)).pop();
    assert_eq!(newest, Some(ana.copy.text()));
}

#[tokio::test]
async fn spec_shareddoc_005_who_is_shown_from_outside() {
    let world = world("text");
    let mut ben = world.window("ben").await;
    let doc = DocId::new(DOC);
    let ana = Caller {
        author: Author {
            kind: AuthorKind::Person,
            person: PersonId::new("ana"),
            surface: "nessa_cloud".into(),
        },
        organization: OrganizationId::new("org").unwrap(),
        app: AppNamespace::DEFAULT,
    };
    let carrier = world.docs.join_unseen(&doc, ana, None).await.unwrap();
    let cases = [
        (
            "nessa-account:zoe",
            Some("Zoe"),
            false,
            "invited",
            "Zoe",
            1 << 31,
        ),
        (
            "nessa-guest:1",
            Some("Mia"),
            false,
            "guest",
            "Mia",
            (1 << 31) + 1,
        ),
        (
            "nessa-account:bot",
            Some("Helper"),
            true,
            "agent",
            "Helper",
            (1 << 31) + 2,
        ),
        (
            "nessa-account:anon-bot",
            Some("   "),
            true,
            "agent",
            "Agent",
            (1 << 31) + 3,
        ),
        (
            "nessa-guest:2",
            None,
            false,
            "guest",
            "Someone",
            (1 << 31) + 4,
        ),
        (
            "nessa-account:unnamed",
            Some(""),
            false,
            "invited",
            "Someone",
            (1 << 31) + 5,
        ),
    ];
    for (person, name, agent, kind, expected_name, writer) in cases {
        let shown = OutsidePresence {
            person: PersonId::new(person),
            writer: WriterId::new(writer),
            name: name.map(str::to_owned),
            agent,
            data: Some(vec![1]),
        };
        let docs = &world.docs;
        docs.show_outside(&carrier.live, shown).await.unwrap();
        let (event_name, payload) = ben.told().await;
        assert_eq!(event_name, "docs.presenceChanged");
        assert_eq!(payload["by"]["kind"], kind);
        assert_eq!(payload["by"]["name"], expected_name);
        assert_eq!(payload["by"]["person"], person);
        assert_eq!(payload["here"], Value::Bool(true));
    }
}

#[tokio::test]
async fn spec_livedoc_014_a_part_is_read_once() {
    let world = world("text");
    let (desk, _signals) = world.connect("ana");
    let joined = desk.join(DOC, None).await.unwrap();
    assert_eq!((joined.parts, joined.can_write), (1, true));
    assert_eq!(desk.part(&joined.live_id, 1), Ok(None));
    assert!(matches!(desk.part(&joined.live_id, 0), Ok(Some(_))));
    assert_eq!(desk.part(&joined.live_id, 0), Ok(None));
    assert_eq!(desk.part("another", 0), Err(DocRefusal::Ended));
}

#[tokio::test]
async fn spec_livedoc_014_another_connections_live_id() {
    let world = world("text");
    let ana = world.window("ana").await;
    let ben = world.window("ben").await;
    let ended = Err(DocRefusal::Ended);
    assert_eq!(ben.desk.presence(&ana.live_id, vec![1]).await, ended);
    assert_eq!(ben.desk.done(&ana.live_id).await.map(|_| ()), ended);
    ben.desk.leave(&ana.live_id).await;
    assert_eq!(ana.desk.presence(&ana.live_id, vec![1]).await, Ok(()));
}

#[tokio::test]
async fn spec_livedoc_014_told_why_it_ended() {
    let world = world("text");
    let mut ana = world.window("ana").await;
    let mut ben = world.window("ben").await;
    let doc = DocId::new(DOC);
    world.access.allow(&doc, &PersonId::new("ben"), None);
    let person = PersonId::new("ben");
    world.docs.access_changed(Some(&doc), Some(&person)).await;
    loop {
        let (name, payload) = ben.told().await;
        if name == "docs.followEnded" {
            assert_eq!(payload["reason"], "access_ended");
            break;
        }
    }
    let ended = Err(DocRefusal::Ended);
    assert_eq!(ben.desk.presence(&ben.live_id, vec![1]).await, ended);
    ana.told().await;
    let (name, left) = ana.told().await;
    assert_eq!(
        (name, &left["here"]),
        ("docs.presenceChanged", &Value::Bool(false))
    );
    world.docs.removed(&doc).await.unwrap();
    let (name, payload) = ana.told().await;
    assert_eq!(
        (name, &payload["reason"]),
        ("docs.followEnded", &"removed".into())
    );
}

#[tokio::test]
async fn spec_livedoc_014_a_closed_connection_leaves() {
    let world = world("text");
    let mut ana = world.window("ana").await;
    let ben = world.window("ben").await;
    ana.told().await;
    drop(ben);
    let (name, left) = ana.told().await;
    assert_eq!(
        (name, &left["here"]),
        ("docs.presenceChanged", &Value::Bool(false))
    );
}

#[tokio::test]
async fn spec_livedoc_014_documents_on_one_connection() {
    let world = world("text");
    let (desk, _signals) = world.connect("ana");
    let mut joined = Vec::new();
    for _ in 0..MAX_JOINED {
        joined.push(desk.join(DOC, None).await.unwrap().live_id);
    }
    assert_eq!(desk.join(DOC, None).await, Err(DocRefusal::Full));
    desk.leave(&joined[0]).await;
    assert!(desk.join(DOC, None).await.is_ok());
}

#[derive(Default)]
struct FirstAskFails(AtomicUsize);

impl PersonAdmin for FirstAskFails {
    fn rename<'a>(&'a self, _: PersonRenameRequest) -> PortFuture<'a, u64, PersonAdminError> {
        Box::pin(async { Err(PersonAdminError::Unavailable) })
    }

    fn names<'a>(
        &'a self,
        _: &'a OrganizationId,
        people: &'a [PrincipalId],
    ) -> PortFuture<'a, BTreeMap<PrincipalId, PersonName>, PersonAdminError> {
        let ask = self.0.fetch_add(1, Ordering::SeqCst);
        Box::pin(async move {
            if ask == 0 {
                return Err(PersonAdminError::Unavailable);
            }
            let named = |person: &PrincipalId| (person.clone(), PersonName::new("Ben B").unwrap());
            Ok(people.iter().map(named).collect())
        })
    }
}

#[tokio::test]
async fn spec_livedoc_014_a_name_that_could_not_be_read() {
    let world = world("one");
    let people = Arc::new(FirstAskFails::default());
    let (ana, mut signals) = world.connect_with("ana", Some(people.clone()));
    let joined = ana.join(DOC, None).await.unwrap();
    ana.part(&joined.live_id, 0).unwrap();
    let mut ben = world.window("ben").await;
    let here = signals.recv().await.unwrap().payload;
    assert_eq!(here["by"]["name"], "Someone");
    for at in 0..2 {
        ben.types(at, "x").await;
        let changed = signals.recv().await.unwrap().payload;
        assert_eq!(changed["by"]["name"], "Ben B");
    }
    assert_eq!(people.0.load(Ordering::SeqCst), 2);
}

#[tokio::test]
async fn spec_livedoc_014_told_only_after_reading() {
    let world = world("one");
    let (ana, mut signals) = world.connect("ana");
    let joined = ana.join(DOC, None).await.unwrap();
    let mut ben = world.window("ben").await;
    ben.types(0, "x").await;
    for _ in 0..64 {
        tokio::task::yield_now().await;
    }
    assert!(signals.try_recv().is_err());
    ana.part(&joined.live_id, 0).unwrap();
    assert_eq!(signals.recv().await.unwrap().name, "docs.presenceChanged");
    assert_eq!(signals.recv().await.unwrap().name, "docs.changed");
}

#[tokio::test]
async fn spec_livedoc_014_unread_documents_on_one_connection() {
    let world = world(&"d".repeat(1 << 20));
    let (desk, _signals) = world.connect("ana");
    let mut joined = Vec::new();
    while let Ok(one) = desk.join(DOC, None).await {
        joined.push(one);
    }
    assert_eq!(joined.len(), MAX_UNREAD_BYTES / (1 << 20) - 1);
    for part in 0..joined[0].parts {
        desk.part(&joined[0].live_id, part).unwrap();
    }
    assert!(desk.join(DOC, None).await.is_ok());
    assert_eq!(desk.join(DOC, None).await, Err(DocRefusal::Full));
}

#[tokio::test]
async fn spec_livedoc_014_nothing_more_once_access_ends() {
    let world = world(&"d".repeat(2 * PIECE_BYTES));
    let doc = DocId::new(DOC);
    let ben = PersonId::new("ben");
    let (unread, mut told) = world.connect("ben");
    let first = unread.join(DOC, None).await.unwrap().live_id;
    let (reading, mut pieces) = world.connect("ben");
    let second = reading.join(DOC, None).await.unwrap().live_id;
    reading.part(&second, 0).unwrap();
    let mut ana = world.window("ana").await;
    ana.types(0, &"p".repeat(28 * PIECE_BYTES)).await;
    while pieces.recv().await.unwrap().name != "docs.changed" {}
    world.access.allow(&doc, &ben, None);
    world.docs.access_changed(Some(&doc), Some(&ben)).await;
    assert_eq!(reading.part(&second, 1), Err(DocRefusal::Ended));
    assert_eq!(told.recv().await.unwrap().name, "docs.followEnded");
    assert_eq!(unread.part(&first, 0), Err(DocRefusal::Ended));
    let mut more = 0;
    while pieces.recv().await.unwrap().name != "docs.followEnded" {
        more += 1;
    }
    assert!(more < 20, "{more}");
}

#[derive(Default)]
struct Renamed(std::sync::Mutex<String>);

impl PersonAdmin for Renamed {
    fn rename<'a>(&'a self, _: PersonRenameRequest) -> PortFuture<'a, u64, PersonAdminError> {
        Box::pin(async { Err(PersonAdminError::Unavailable) })
    }

    fn names<'a>(
        &'a self,
        _: &'a OrganizationId,
        people: &'a [PrincipalId],
    ) -> PortFuture<'a, BTreeMap<PrincipalId, PersonName>, PersonAdminError> {
        let name = PersonName::new(self.0.lock().unwrap().as_str()).unwrap();
        let named = people.iter().map(|person| (person.clone(), name.clone()));
        let named = named.collect();
        Box::pin(async move { Ok(named) })
    }
}

#[tokio::test]
async fn spec_livedoc_014_a_new_name_on_the_next_join() {
    let world = world("one");
    let people = Arc::new(Renamed("Ben".to_owned().into()));
    let (ana, mut signals) = world.connect_with("ana", Some(people.clone()));
    let joined = ana.join(DOC, None).await.unwrap();
    ana.part(&joined.live_id, 0).unwrap();
    let mut windows = Vec::new();
    for name in ["Ben", "Benedict"] {
        *people.0.lock().unwrap() = name.into();
        windows.push(world.window("ben").await);
        let here = signals.recv().await.unwrap().payload;
        assert_eq!(here["by"]["name"], name);
    }
}

#[tokio::test]
async fn spec_livedoc_021_one_key_for_one_person() {
    let world = world("plan");
    let hub =
        |root: &[u8]| DocHub::new(world.docs.clone(), None).with_person_keys(PersonKeys::new(root));
    let ask = |hub: DocHub, organization: &str, person: &str| {
        let owner = DocOwner {
            organization: OrganizationId::new(organization).unwrap(),
            principal: PrincipalId::new(person).unwrap(),
            app: AppNamespace::DEFAULT,
            surface: "window".into(),
        };
        hub.connect(owner).0.person_key().unwrap()
    };
    let key = ask(hub(b"root"), "org", "ana");
    assert_eq!(ask(hub(b"root"), "org", "ana"), key);
    for other in [
        ask(hub(b"root"), "org", "ben"),
        ask(hub(b"root"), "other", "ana"),
        ask(hub(b"root"), "orga", "na"),
        ask(hub(b"another"), "org", "ana"),
    ] {
        assert_ne!(other, key);
    }
    let (desk, _signals) = world.connect("ana");
    assert_eq!(desk.person_key(), None);
}

#[tokio::test]
async fn empty_presence_clears_cursor_data_to_none() {
    let world = world("plan");
    let mut ana = world.window("ana").await;
    let ben = world.window("ben").await;
    let _joined_ben = ana.signals.recv().await.unwrap();

    ben.desk
        .presence(&ben.live_id, vec![1, 2, 3])
        .await
        .unwrap();
    let shown = ana.signals.recv().await.unwrap();
    assert_eq!(shown.name, "docs.presenceChanged");
    assert_eq!(shown.payload["here"], Value::Bool(true));
    assert!(shown.payload["data"].is_string());

    ben.desk.presence(&ben.live_id, Vec::new()).await.unwrap();
    let cleared = ana.signals.recv().await.unwrap();
    assert_eq!(cleared.name, "docs.presenceChanged");
    assert_eq!(cleared.payload["here"], Value::Bool(true));
    assert!(cleared.payload.get("data").is_none_or(Value::is_null));
}

#[tokio::test]
async fn binary_ws_joined_writer_can_save_version_via_doc_desk_done() {
    use nessa_docs_core::binary_sync::{SyncFrame, SyncMessage};

    let world = world("plan");
    let doc = DocId::new(DOC);
    world
        .access
        .allow(&doc, &PersonId::new("carol"), Some(AccessAsk::Read));

    let owner_of = |person: &str| DocOwner {
        organization: OrganizationId::new("org").unwrap(),
        principal: PrincipalId::new(person).unwrap(),
        app: AppNamespace::DEFAULT,
        surface: "window".into(),
    };

    let hub = DocHub::new(world.docs.clone(), None);
    let (ana_bin, _ana_out) = hub.connect_binary(owner_of("ana"));
    let (carol_bin, _carol_out) = hub.connect_binary(owner_of("carol"));
    let (ana_desk, _ana_sig) = hub.connect(owner_of("ana"));
    let (ben_desk, _ben_sig) = hub.connect(owner_of("ben"));
    let (carol_desk, _carol_sig) = hub.connect(owner_of("carol"));

    assert_eq!(ana_desk.done(DOC).await, Err(DocRefusal::Ended));

    let join_frame = SyncFrame::new(DOC, SyncMessage::sync_step_1([]).unwrap()).unwrap();
    let reply = ana_bin.handle_frame(&join_frame).await.unwrap().unwrap();
    let decoded = SyncFrame::decode(&reply).unwrap();
    let (writer, initial_change) = match decoded.message() {
        SyncMessage::SyncStep2 { writer, state, .. } => (*writer, state.as_bytes().to_vec()),
        other => panic!("expected SyncStep2, got {other:?}"),
    };
    let mut copy = YrsMerge.open(WriterId::new(writer)).unwrap();
    copy.merge(&initial_change).unwrap();
    let edit = copy
        .splice(&[Splice {
            at: 4,
            delete: 0,
            insert: " updated".into(),
        }])
        .unwrap()
        .unwrap();
    let update_frame = SyncFrame::new(DOC, SyncMessage::update(0, edit).unwrap()).unwrap();
    ana_bin.handle_frame(&update_frame).await.unwrap();

    assert_eq!(ben_desk.done(DOC).await, Err(DocRefusal::Ended));

    carol_bin.handle_frame(&join_frame).await.unwrap();
    assert_eq!(carol_desk.done(DOC).await, Err(DocRefusal::ReadOnly));

    assert_eq!(ana_desk.done(DOC).await, Ok(2));
    assert_eq!(
        world.versions.texts(&doc).pop(),
        Some("plan updated".to_owned())
    );

    ana_bin.close().await;
    assert_eq!(ana_desk.done(DOC).await, Err(DocRefusal::Ended));
}
