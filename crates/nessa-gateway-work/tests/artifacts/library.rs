use super::*;
use nessa_agent_domain::common::value_objects::{MediaType, Sha256Digest};
use nessa_agent_ports::agent_execution::sessions::{
    ArtifactId, ArtifactName, ArtifactSource, PublishedFile,
};
use nessa_artifacts::application::{ArtifactOwner, LibraryPlace, ListedArtifact};
use nessa_artifacts::domain::{FirstLine, FolderId, Opening, Place};
use nessa_auth_ports::domain::{AppNamespace, OrganizationId, Owner, PrincipalId};
use nessa_protocol::protocol::{OutgoingMessage, ResponseFrame};
use nessa_session_view::domain::ConversationId;

fn row(seq: u64, name: &str) -> LibraryRow {
    LibraryRow {
        conversation: Some(ConversationId::new("6f1c2c9e-5a0b-4b5e-9a39-7c2f1d0e8b11").unwrap()),
        artifact: ListedArtifact {
            id: ArtifactId::from_bytes([0; 16]),
            owner: ArtifactOwner {
                owner: Owner::person(
                    OrganizationId::new("org").unwrap(),
                    PrincipalId::new("person").unwrap(),
                ),
                app: AppNamespace::DEFAULT,
            },
            name: ArtifactName::new(name).unwrap(),
            title: None,
            made_in: None,
            chats: Vec::new(),
            change: 1,
            version: 1,
            file: file("text/markdown", 3),
            source: ArtifactSource::Person,
            recorded_at_ms: 7,
            opened_at_ms: None,
            at: LibraryPlace {
                at: 1_000 + seq,
                seq,
            },
            place: Place::Top,
            project: None,
        },
        place: Some(Place::Top),
        kind: Kind::Document,
        reach: LibraryReach::Own,
        channel: None,
        title: Some("A chat".to_owned()),
    }
}

fn file(media_type: &str, size: u64) -> PublishedFile {
    PublishedFile::new(
        Sha256Digest::from_bytes([0xaa; 32]),
        MediaType::parse(media_type).unwrap(),
        size,
    )
    .unwrap()
}

fn page(rows: Vec<LibraryRow>, next: Option<u64>) -> LibraryPage {
    LibraryPage {
        incarnation: "f".repeat(32),
        rows,
        next: next.map(|seq| LibraryPlace {
            at: 1_000 + seq,
            seq,
        }),
        whole: true,
        kinds: None,
        apps: None,
    }
}

#[test]
fn spec_library_007_a_page_stops_before_its_rows_pass_the_byte_budget_and_names_the_last_row() {
    let name = "n".repeat(250);
    let rows: Vec<LibraryRow> = (1..=200).rev().map(|seq| row(seq, &name)).collect();
    let answer = fitted(LibrarySort::Newest, page(rows, None)).unwrap();
    assert!(
        answer.items.len() < 200,
        "200 long rows do not fit one page"
    );
    let used: usize = answer
        .items
        .iter()
        .map(|row| serde_json::to_vec(row).unwrap().len() + 1)
        .sum();
    assert!(used <= LIBRARY_PAGE_BYTES);
    let next = answer.next.expect("a cut page names where the next starts");
    assert_eq!(next.seq, 201 - answer.items.len() as u64);
    assert_eq!(next.incarnation, "f".repeat(32));
}

#[test]
fn spec_library_007_a_page_that_fits_keeps_the_walks_next() {
    let answer = fitted(
        LibrarySort::Newest,
        page(vec![row(9, "a.md"), row(4, "b.md")], Some(4)),
    )
    .unwrap();
    assert_eq!(answer.items.len(), 2);
    assert_eq!(answer.next.as_ref().map(|next| next.seq), Some(4));
    assert_eq!(answer.items[0].kind, ArtifactKind::Document);
    assert_eq!(answer.items[0].publisher, ArtifactActorKind::Person);
    assert_eq!(answer.items[0].session_title.as_deref(), Some("A chat"));
    assert_eq!(answer.next.and_then(|next| next.at_ms), None);
    assert_eq!(answer.items[0].recent_at_ms, None);
    let last = fitted(LibrarySort::Newest, page(vec![row(9, "a.md")], None)).unwrap();
    assert!(last.next.is_none());
}

#[test]
fn spec_library_010_a_recent_page_names_its_next_by_place_and_says_the_open() {
    let mut opened = row(9, "a.md");
    opened.artifact.opened_at_ms = Some(5_000);
    let answer = fitted(
        LibrarySort::Recent,
        page(vec![opened, row(4, "b.md")], Some(4)),
    )
    .unwrap();
    let next = answer.next.expect("later rows may remain");
    assert_eq!((next.seq, next.at_ms), (4, Some(1_004)));
    assert_eq!(answer.items[0].opened_at_ms, Some(5_000));
    assert_eq!(answer.items[1].opened_at_ms, None);
    assert_eq!(
        answer
            .items
            .iter()
            .map(|row| row.recent_at_ms)
            .collect::<Vec<_>>(),
        vec![Some(1_009), Some(1_004)]
    );
    let name = "n".repeat(250);
    let rows: Vec<LibraryRow> = (1..=200).rev().map(|seq| row(seq, &name)).collect();
    let cut = fitted(LibrarySort::Recent, page(rows, None)).unwrap();
    let next = cut.next.expect("a cut page names the last row kept");
    assert_eq!(next.at_ms, Some(1_000 + next.seq));
}

#[test]
fn spec_library_004_every_wire_kind_is_one_library_kind() {
    for kind in Kind::ALL {
        assert_eq!(domain_kind(kind_told(kind)), kind);
    }
}

#[test]
fn spec_library_007_a_limit_or_query_past_the_schema_bound_is_refused() {
    let params = |limit: Option<u64>, query: Option<String>| ArtifactsListParams {
        folder_id: None,
        sort: ArtifactLibrarySort::Newest,
        after: None,
        limit,
        project_id: None,
        reach: None,
        kind: None,
        plugin: None,
        query,
    };
    assert_eq!(ask(params(None, None)).unwrap().limit, DEFAULT_LIBRARY_PAGE);
    assert_eq!(
        ask(params(Some(MAX_LIBRARY_PAGE as u64), None))
            .unwrap()
            .limit,
        MAX_LIBRARY_PAGE
    );
    for limit in [0, MAX_LIBRARY_PAGE as u64 + 1] {
        assert!(ask(params(Some(limit), None)).is_none());
    }
    assert!(ask(params(None, Some("é".repeat(MAX_LIBRARY_QUERY_CHARS)))).is_some());
    assert!(ask(params(None, Some("é".repeat(MAX_LIBRARY_QUERY_CHARS + 1)))).is_none());
    assert!(ask(ArtifactsListParams {
        folder_id: None,
        project_id: Some("not-a-channel".into()),
        ..params(None, None)
    })
    .is_none());
}

#[test]
fn spec_library_010_a_cursor_place_past_the_listings_range_is_refused() {
    let params = |at: u64| ArtifactsListParams {
        folder_id: None,
        sort: ArtifactLibrarySort::Recent,
        after: Some(ArtifactLibraryCursor {
            incarnation: "f".repeat(32),
            seq: 1,
            at_ms: Some(at),
        }),
        limit: None,
        project_id: None,
        reach: None,
        kind: None,
        plugin: None,
        query: None,
    };
    assert_eq!(
        ask(params(i64::MAX.unsigned_abs()))
            .unwrap()
            .cursor
            .unwrap()
            .at,
        Some(i64::MAX.unsigned_abs())
    );
    assert!(ask(params(i64::MAX.unsigned_abs() + 1)).is_none());
}

#[test]
fn spec_library_011_a_first_pages_kinds_reach_the_wire_and_a_byte_cut_keeps_them() {
    let name = "n".repeat(250);
    let rows: Vec<LibraryRow> = (1..=200).rev().map(|seq| row(seq, &name)).collect();
    let answer = fitted(
        LibrarySort::Newest,
        LibraryPage {
            kinds: Some(vec![Kind::Document, Kind::Archive]),
            ..page(rows, None)
        },
    )
    .unwrap();
    assert!(answer.next.is_some(), "the page was cut by bytes");
    assert_eq!(
        answer.kinds,
        Some(vec![ArtifactKind::Document, ArtifactKind::Archive])
    );
    let none = fitted(LibrarySort::Newest, page(vec![row(9, "a.md")], None)).unwrap();
    assert_eq!(none.kinds, None);
}

#[test]
fn spec_plugin_010_the_library_names_an_apps_artifact_and_filters_by_app() {
    let app = |id: &str| nessa_types::app_identity::ExtensionAppId::new(id).unwrap();
    let mut saved = row(9, "Sheet.md");
    saved.artifact.source = ArtifactSource::App {
        app: app("student-workspace"),
    };
    let answer = fitted(
        LibrarySort::Newest,
        LibraryPage {
            apps: Some(vec![app("notes"), app("student-workspace")]),
            ..page(vec![saved, row(4, "Plan.md")], None)
        },
    )
    .unwrap();
    assert_eq!(answer.items[0].plugin.as_deref(), Some("student-workspace"));
    assert_eq!(answer.items[0].publisher, ArtifactActorKind::Person);
    assert_eq!(answer.items[1].plugin, None);
    assert_eq!(
        answer.plugins,
        Some(vec!["notes".to_owned(), "student-workspace".to_owned()])
    );
    let params = |app: &str| ArtifactsListParams {
        folder_id: None,
        sort: ArtifactLibrarySort::Newest,
        after: None,
        limit: None,
        project_id: None,
        reach: None,
        kind: None,
        plugin: Some(app.to_owned()),
        query: None,
    };
    assert_eq!(
        ask(params("student-workspace")).unwrap().app,
        Some(app("student-workspace"))
    );
    for refused in ["", "Notes", "nessa", "a b"] {
        assert!(ask(params(refused)).is_none());
    }
}

#[test]
fn spec_plugin_010_a_worst_case_first_page_fits_one_frame() {
    let app = |index: usize| ExtensionAppId::new(format!("{index:0>64}")).unwrap();
    let rows: Vec<LibraryRow> = (1..=MAX_LIBRARY_PAGE as u64)
        .rev()
        .map(|seq| {
            let base = row(seq, &"\"".repeat(255));
            LibraryRow {
                artifact: ListedArtifact {
                    file: file(&format!("a/{}", "b".repeat(125)), 67_108_864),
                    title: FirstLine::new(&"\"".repeat(FirstLine::MAX_BYTES)),
                    version: u32::MAX,
                    recorded_at_ms: u64::MAX,
                    source: ArtifactSource::App { app: app(0) },
                    opened_at_ms: Some(u64::MAX),
                    at: LibraryPlace {
                        at: i64::MAX.unsigned_abs(),
                        seq,
                    },
                    ..base.artifact
                },
                reach: LibraryReach::Group,
                channel: Some("ch_aaaaaaaaaa".to_owned()),
                place: Some(Place::Folder(FolderId::parse(&"f".repeat(32)).unwrap())),
                title: Some("\"".repeat(256)),
                ..base
            }
        })
        .collect();
    let answer = fitted(
        LibrarySort::Recent,
        LibraryPage {
            next: Some(LibraryPlace {
                at: i64::MAX.unsigned_abs(),
                seq: i64::MAX.unsigned_abs(),
            }),
            kinds: Some(Kind::ALL.to_vec()),
            apps: Some((0..64).map(app).collect()),
            ..page(rows, None)
        },
    )
    .unwrap();
    assert!(answer.next.is_some());
    assert_eq!(answer.plugins.as_ref().map(Vec::len), Some(64));
    let wire =
        OutgoingMessage::Response(ResponseFrame::success(&"r".repeat(256), &answer).unwrap())
            .to_wire_text()
            .unwrap();
    assert!(
        wire.len() <= nessa_protocol::protocol::MAX_PAYLOAD_BYTES as usize,
        "{} bytes",
        wire.len()
    );
}

#[test]
fn spec_library_005_a_row_whose_chat_is_gone_names_no_chat() {
    let mut left = row(9, "Plan.md");
    left.conversation = None;
    left.title = None;
    let answer = fitted(LibrarySort::Newest, page(vec![left], None)).unwrap();
    let wire = serde_json::to_value(&answer.items[0]).unwrap();
    assert!(wire.get("sessionId").is_none());
    assert!(wire.get("sessionTitle").is_none());
    assert_eq!(wire["name"], "Plan.md");
}

#[test]
fn spec_library_029_a_row_says_its_first_line() {
    let opening = Opening::of(b"# The <b>plan</b>\n");
    let mut titled = row(9, "Plan.md");
    titled.artifact.title = FirstLine::of("text/markdown", &opening);
    let rows = vec![titled, row(8, "Notes.md")];
    let answer = fitted(LibrarySort::Newest, page(rows, None)).unwrap();
    let wire = serde_json::to_value(&answer.items).unwrap();
    assert_eq!(wire[0]["title"], "The plan");
    assert_eq!(wire[0]["name"], "Plan.md");
    assert!(wire[1].get("title").is_none());
}

#[test]
fn spec_folder_007_a_row_says_its_folder_and_project_and_a_shared_one_says_neither() {
    let folder = FolderId::parse(&"7".repeat(32)).unwrap();
    let mut inside = row(9, "Plan.md");
    inside.place = Some(Place::Folder(folder));
    inside.channel = Some("ch_aaaaaaaaaa".to_owned());
    let mut shared = row(4, "Shared.md");
    shared.place = None;
    let answer = fitted(LibrarySort::Newest, page(vec![inside, shared], None)).unwrap();
    let wire = |at: usize| serde_json::to_value(&answer.items[at]).unwrap();
    assert_eq!(wire(0)["place"]["folderId"], folder.to_string());
    assert_eq!(wire(0)["projectId"], "ch_aaaaaaaaaa");
    assert_eq!(wire(0)["revision"], 1);
    assert!(wire(1).get("place").is_none());
}
