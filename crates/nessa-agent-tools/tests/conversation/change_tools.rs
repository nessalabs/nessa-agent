use super::*;
use nessa_changes::application::{BaseFacts, ChangesError, ReadyChange};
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
        old_mode: 0,
        new_mode: 0o100_644,
    }
}

fn ready(count: usize) -> ConversationChanges {
    let files = (0..count)
        .map(|at| file(&format!("f{at:03}.txt")))
        .collect();
    ConversationChanges::Read(ChangesRead::Ready(Arc::new(ReadyChange {
        turn: None,
        root: PathBuf::from("/repo"),
        repository: BaseFacts {
            name: "repo".to_owned(),
            branch: Some("work".to_owned()),
            base_ref: Some("main".to_owned()),
            base_commit: None,
            github: Some("nessalabs/nessa-agent".into()),
        },
        listing: Listing::new(&[Some("/repo")], None, files, false),
    })))
}

#[test]
fn a_long_listing_comes_in_pages_of_one_version_without_blobs() {
    let changes = ready(2000);
    let mut offset = 0;
    let mut seen = 0;
    let mut version = None;
    loop {
        let page = listing(&changes, offset).expect("a page");
        let rows = page["files"].as_array().expect("files").len();
        assert!((1..=MAX_TOOL_ROWS).contains(&rows));
        assert!(page.to_string().len() <= MAX_TOOL_PAGE_BYTES);
        assert!(page["files"][0].get("newBlob").is_none());
        assert_eq!(page["repository"]["baseRef"], json!("main"));
        assert_eq!(page["totals"]["files"], json!(2000));
        assert_eq!(page["offset"], json!(offset));
        let this = page["version"].clone();
        assert_eq!(version.get_or_insert(this.clone()), &this);
        seen += rows;
        match page["next"].as_u64() {
            Some(next) => offset = next,
            None => break,
        }
    }
    assert_eq!(seen, 2000);
    assert!(listing(&changes, 2000).is_none());
    assert_eq!(listing(&ready(0), 0).expect("empty")["files"], json!([]));
}

#[test]
fn a_conversation_without_changes_says_why() {
    assert_eq!(
        listing(&ConversationChanges::Elsewhere, 0),
        Some(json!({"state": "elsewhere"}))
    );
    assert_eq!(
        listing(&ConversationChanges::Read(ChangesRead::NotRepository), 0),
        Some(json!({"state": "notRepository"}))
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
        json!("revision_moved")
    );
    assert_eq!(
        refused_value["structuredContent"]["currentVersion"],
        json!(current.as_str())
    );
    assert_eq!(
        refused(&ChangesFailure::NotFound, failure),
        json!({"failed": "session_not_found"})
    );
}
