use super::*;
use nessa_changes::application::{BaseFacts, ReadyChange};
use nessa_changes::domain::{
    ChangeVersion, ChangedFile, ChangedStatus, GuideRefusal, Listing, NewSide, RepoPath,
};
use std::path::PathBuf;
use std::sync::Arc;

fn file(path: &str) -> ChangedFile {
    ChangedFile {
        path: RepoPath::parse(path).expect("path"),
        old_path: None,
        status: ChangedStatus::Added,
        additions: 1,
        deletions: 0,
        binary: false,
        old_blob: None,
        new_side: NewSide::Absent,
    }
}

fn ready(count: usize) -> ConversationChanges {
    let files = (0..count)
        .map(|at| file(&format!("f{at:03}.txt")))
        .collect();
    ConversationChanges::Read(ChangesRead::Ready(Arc::new(ReadyChange {
        root: PathBuf::from("/repo"),
        repository: BaseFacts {
            name: "repo".to_owned(),
            branch: Some("work".to_owned()),
            base_ref: Some("main".to_owned()),
            base_commit: None,
        },
        listing: Listing::new(None, files, false),
    })))
}

fn three_files(page: &Value) -> bool {
    page["files"]
        .as_array()
        .is_some_and(|files| files.len() <= 3)
}

fn always(_: &Value) -> bool {
    true
}

#[test]
fn a_long_listing_comes_in_pages_of_one_version() {
    let changes = ready(7);
    let first = page(&changes, 0, three_files);
    assert_eq!(first["files"].as_array().map(Vec::len), Some(3));
    assert_eq!(first["next"], json!(3));
    let second = page(&changes, 3, three_files);
    assert_eq!(second["files"][0]["path"], json!("f003.txt"));
    assert_eq!(second["version"], first["version"]);
    let last = page(&changes, 6, three_files);
    assert_eq!(last["files"].as_array().map(Vec::len), Some(1));
    assert!(last.get("next").is_none());
    assert_eq!(last["totals"]["files"], json!(7));
}

#[test]
fn a_listing_that_fits_has_no_next() {
    let whole = page(&ready(2), 0, always);
    assert_eq!(whole["state"], json!("ready"));
    assert_eq!(whole["root"], json!("/repo"));
    assert_eq!(whole["repository"]["base"], json!("main"));
    assert!(whole.get("next").is_none());
    let past = page(&ready(2), 9, always);
    assert_eq!(past["files"], json!([]));
}

#[test]
fn a_conversation_without_changes_says_why() {
    assert_eq!(
        page(&ConversationChanges::Elsewhere, 0, always),
        json!({"state": "elsewhere"})
    );
    assert_eq!(
        page(
            &ConversationChanges::Read(ChangesRead::NotRepository),
            0,
            always
        ),
        json!({"state": "notRepository"})
    );
}

fn failure(code: &str) -> Value {
    json!({"failed": code})
}

#[test]
fn a_stale_guide_names_the_current_version() {
    let current = ChangeVersion::parse(&"a".repeat(64)).expect("version");
    let refused_value = refused(
        &ChangesFailure::Changes(ChangesError::Guide(GuideRefusal::Stale {
            current: current.clone(),
        })),
        failure,
    );
    assert_eq!(refused_value["isError"], json!(true));
    assert_eq!(
        refused_value["structuredContent"]["error"],
        json!("guide_stale")
    );
    assert_eq!(
        refused_value["structuredContent"]["currentVersion"],
        json!(current.as_str())
    );
    assert_eq!(
        refused(&ChangesFailure::NotFound, failure),
        json!({"failed": "conversation_not_found"})
    );
}
