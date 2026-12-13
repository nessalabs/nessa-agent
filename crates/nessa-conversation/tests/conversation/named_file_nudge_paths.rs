use super::{created_documents, named_paths, FirstSeen};
use nessa_sdk::domain::agent_execution::tools::{
    FileLocation, FilePath, ToolCallId, ToolCallUpdate, ToolContent, ToolKind, ToolObservation,
    ToolStatus,
};

fn write(
    id: &str,
    kind: ToolKind,
    status: ToolStatus,
    path: &str,
    old: Option<&str>,
) -> ToolObservation {
    ToolObservation::default().with_update(ToolCallUpdate::new(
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
    ))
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
            created: vec![(0, "/w/brief.md".to_owned()), (1, "site.html".to_owned())],
            seen: Vec::new(),
        }
    );
}

fn read(id: &str, path: &str) -> ToolObservation {
    ToolObservation::default().with_update(ToolCallUpdate::new(
        ToolCallId::new(id).unwrap(),
        None,
        Some(ToolKind::Read),
        Some(ToolStatus::Completed),
        Some(vec![FileLocation::new(FilePath::new(path).unwrap(), None)]),
        None,
    ))
}

#[test]
fn spec_nudge_005_a_write_over_a_path_the_chat_saw_before_is_not_created() {
    let earlier = vec![read("r", "/w/README.md"), read("s", "docs/guide.md")];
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
            (5, "/w/docs/guide.md".to_owned()),
            (6, "/w/brief.md".to_owned())
        ]
    );
    assert_eq!(first.seen, vec![(1, "docs/guide.md".to_owned())]);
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
