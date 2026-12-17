use super::{created_documents, named_candidates, named_paths, Call, FirstSeen};
use crate::application::{
    FolderFile, FolderFileRefusal, FolderFiles, FolderPath, NamedFileFound, PublishFuture,
};
use nessa_sdk::domain::agent_execution::tools::{
    FileLocation, FilePath, ToolCallId, ToolCallUpdate, ToolContent, ToolKind, ToolStatus,
};
use std::path::{Path, PathBuf};

fn write(id: &str, kind: ToolKind, status: ToolStatus, path: &str, old: Option<&str>) -> Call {
    Call::of([ToolCallUpdate::new(
        ToolCallId::new(id).unwrap(),
        None,
        Some(kind),
        Some(status),
        None,
        Some(vec![ToolContent::diff(
            FilePath::new(path).unwrap(),
            old.map(str::to_owned),
            "# text\n",
        )]),
    )])
}

#[test]
fn spec_nudge_005_a_document_or_page_the_turn_created_is_a_candidate() {
    let calls = vec![
        write(
            "a",
            ToolKind::Edit,
            ToolStatus::Completed,
            "/w/brief.md",
            None,
        ),
        write(
            "b",
            ToolKind::Edit,
            ToolStatus::Completed,
            "site.html",
            None,
        ),
        write(
            "c",
            ToolKind::Edit,
            ToolStatus::Completed,
            "README.md",
            Some("# old\n"),
        ),
        write("d", ToolKind::Edit, ToolStatus::Completed, "main.rs", None),
        write(
            "h",
            ToolKind::Edit,
            ToolStatus::Completed,
            "issues.dashboard.json",
            None,
        ),
        write(
            "i",
            ToolKind::Edit,
            ToolStatus::Completed,
            "issues.json",
            None,
        ),
        write("e", ToolKind::Edit, ToolStatus::Failed, "draft.md", None),
        write("f", ToolKind::Read, ToolStatus::Completed, "notes.md", None),
        write(
            "g",
            ToolKind::Edit,
            ToolStatus::Completed,
            "/w/brief.md",
            None,
        ),
    ];
    let first = created_documents(Vec::new(), calls);
    assert_eq!(
        first,
        FirstSeen {
            created: vec![
                (1, "/w/brief.md".to_owned()),
                (2, "site.html".to_owned()),
                (5, "issues.dashboard.json".to_owned()),
            ],
            seen: vec![(3, "README.md".to_owned()), (4, "main.rs".to_owned())],
        }
    );
}

fn located(id: &str, paths: &[&str]) -> ToolCallUpdate {
    ToolCallUpdate::new(
        ToolCallId::new(id).unwrap(),
        None,
        Some(ToolKind::Read),
        Some(ToolStatus::Completed),
        Some(
            paths
                .iter()
                .map(|path| FileLocation::new(FilePath::new(*path).unwrap(), None))
                .collect(),
        ),
        None,
    )
}

fn read(id: &str, path: &str) -> Call {
    Call::of([located(id, &[path])])
}

#[test]
fn spec_nudge_005_a_path_any_update_of_a_call_reported_is_touched() {
    let call = Call::of([located("r", &["/w/plan.md"]), located("r", &[])]);
    assert_eq!(call.touched, vec!["/w/plan.md".to_owned()]);
    let first = created_documents(
        Vec::new(),
        vec![
            call,
            write("w", ToolKind::Edit, ToolStatus::Completed, "plan.md", None),
        ],
    );
    assert_eq!(first.seen, vec![(1, "/w/plan.md".to_owned())]);
}

#[test]
fn spec_nudge_005_as_many_earlier_paths_as_the_bound_are_all_checked() {
    let earlier: Vec<String> = (0..1024).map(|n| format!("/w/{n}.txt")).collect();
    let first = created_documents(
        earlier.iter().map(String::as_str).collect(),
        vec![write(
            "w",
            ToolKind::Edit,
            ToolStatus::Completed,
            "brief.md",
            None,
        )],
    );
    assert_eq!(first.created, vec![(1, "brief.md".to_owned())]);
    assert_eq!(first.seen.len(), 1024);
}

#[test]
fn spec_nudge_005_too_many_earlier_paths_to_check_means_nothing_is_created() {
    let earlier: Vec<String> = (0..=1024).map(|n| format!("/w/{n}.txt")).collect();
    let first = created_documents(
        earlier.iter().map(String::as_str).collect(),
        vec![write(
            "w",
            ToolKind::Edit,
            ToolStatus::Completed,
            "brief.md",
            None,
        )],
    );
    assert_eq!(first, FirstSeen::default());
}

#[test]
fn spec_nudge_005_a_write_over_a_path_the_chat_saw_before_is_not_created() {
    let earlier = vec!["/w/README.md", "docs/guide.md"];
    let chain = vec![
        write(
            "a",
            ToolKind::Edit,
            ToolStatus::Completed,
            "/w/README.md",
            None,
        ),
        read("b", "/w/out/plan.md"),
        write(
            "c",
            ToolKind::Edit,
            ToolStatus::Completed,
            "/w/out/plan.md",
            None,
        ),
        write(
            "d",
            ToolKind::Edit,
            ToolStatus::Completed,
            "/w/docs/guide.md",
            None,
        ),
        write(
            "e",
            ToolKind::Edit,
            ToolStatus::Completed,
            "/w/brief.md",
            None,
        ),
        read("f", "brief.md"),
    ];
    let first = created_documents(earlier, chain);
    assert_eq!(
        first.created,
        vec![
            (4, "/w/docs/guide.md".to_owned()),
            (5, "/w/brief.md".to_owned())
        ]
    );
    assert_eq!(
        first.seen,
        vec![
            (0, "/w/README.md".to_owned()),
            (0, "docs/guide.md".to_owned()),
            (2, "/w/out/plan.md".to_owned())
        ]
    );
}

#[test]
fn a_reply_names_code_spans_link_targets_and_path_like_words() {
    let reply = "I wrote the report to `report.md` and the data in [the table](out/data.csv).\n\
        See notes/plan.md, and src/main.rs:42 for the fix.";
    assert_eq!(
        named_paths(reply),
        vec!["report.md", "out/data.csv", "notes/plan.md", "src/main.rs"]
    );
}

#[test]
fn code_blocks_urls_and_plain_words_are_not_names() {
    let reply = "Done. Version 1.2 is out at https://example.com/a.md.\n\
        ```\ncat secret.txt\n```\n\
        Nothing else.";
    assert_eq!(named_paths(reply), Vec::<String>::new());
}

#[test]
fn a_path_is_named_once_and_a_spaced_name_needs_a_code_span() {
    let reply = "Open `my report.md`. Then report.md, and `report.md` again.";
    assert_eq!(named_paths(reply), vec!["my report.md", "report.md"]);
}

#[test]
fn the_nudge_is_written_as_the_desktop_reads_it() {
    use nessa_protocol::conversation::nudge::{nudge_execution, nudge_names, nudge_text};
    let shared: serde_json::Value =
        serde_json::from_str(include_str!("../fixtures/named-file-nudge.json")).unwrap();
    for case in shared["cases"].as_array().unwrap() {
        let names: Vec<String> = serde_json::from_value(case["names"].clone()).unwrap();
        let text = nudge_text(&names).unwrap();
        assert_eq!(
            nudge_execution(case["settled"].as_str().unwrap()),
            case["execution"].as_str().unwrap()
        );
        assert_eq!(text.lines().next(), case["heading"].as_str());
        assert_eq!(nudge_names(&text), Some(names));
    }
}

struct Spellings(Vec<(&'static str, &'static str)>);

impl FolderFiles for Spellings {
    fn open<'a>(
        &'a self,
        _folder: &'a Path,
        _path: &'a str,
    ) -> PublishFuture<'a, FolderFile, FolderFileRefusal> {
        Box::pin(async { Err(FolderFileRefusal::NotFound) })
    }

    fn resolve<'a>(
        &'a self,
        _folder: &'a Path,
        path: &'a str,
    ) -> PublishFuture<'a, FolderPath, FolderFileRefusal> {
        let found = self
            .0
            .iter()
            .find(|(spelling, _)| *spelling == path)
            .map(|(_, inside)| FolderPath {
                real: PathBuf::from("/w").join(inside),
                inside: (*inside).to_owned(),
            })
            .ok_or(FolderFileRefusal::NotFound);
        Box::pin(async move { found })
    }
}

#[tokio::test]
async fn spec_nudge_005_a_file_is_one_candidate_whatever_its_spelling() {
    let files = Spellings(vec![
        ("docs/guide.md", "docs/guide.md"),
        ("/w/docs/guide.md", "docs/guide.md"),
        ("/w/out/brief.md", "out/brief.md"),
        ("out/./brief.md", "out/brief.md"),
        ("brief.md", "out/brief.md"),
    ]);
    let first = FirstSeen {
        created: vec![
            (2, "/w/docs/guide.md".to_owned()),
            (3, "/w/out/brief.md".to_owned()),
            (4, "out/./brief.md".to_owned()),
        ],
        seen: vec![(1, "docs/guide.md".to_owned())],
    };
    let named = named_candidates(&files, Path::new("/w"), &first, Some("See `brief.md`.")).await;
    assert_eq!(
        named
            .iter()
            .map(|each| (each.name.as_str(), each.resolved.clone(), each.found))
            .collect::<Vec<_>>(),
        vec![(
            "out/brief.md",
            PathBuf::from("/w/out/brief.md"),
            NamedFileFound::Created
        )]
    );
    let only_named = named_candidates(
        &files,
        Path::new("/w"),
        &FirstSeen::default(),
        Some("See `docs/guide.md`."),
    )
    .await;
    assert_eq!(
        only_named
            .iter()
            .map(|each| (each.name.as_str(), each.found))
            .collect::<Vec<_>>(),
        vec![("docs/guide.md", NamedFileFound::Named)]
    );
}
