use super::*;

fn range(path: &str, side: Side) -> RangeCheck {
    RangeCheck {
        path: path.to_owned(),
        side,
        start: 1,
        end: 1,
    }
}

#[test]
fn one_pull_request_has_one_place_however_its_repository_is_written() {
    let pull = PullName::new("NessaLabs/Nessa-Agent", 12);
    assert_eq!(pull, PullName::new("nessalabs/nessa-agent", 12));
    assert_eq!(
        pull.root().to_str(),
        Some("github:nessalabs/nessa-agent#12")
    );
    assert!(!pull.root().is_absolute());
    assert_ne!(
        pull.version("a", "main"),
        PullName::new("nessalabs/nessa-agent", 13).version("a", "main")
    );
    assert_ne!(pull.version("a", "main"), pull.version("b", "main"));
    assert_ne!(pull.version("a", "main"), pull.version("a", "next"));
}

#[test]
fn the_last_line_is_the_last_one_the_patch_shows_on_that_side() {
    let patch = "@@ -1,3 +1,4 @@ fn one()\n a\n+@@ -90 +90 @@\n b\n c\n@@ -20,2 +21 @@\n-x\n-y\n+z";
    let change = PullChange::new(
        &PullName::new("a/b", 1),
        "head",
        "main",
        vec![
            PullFile::new("a.rs".into(), ChangedStatus::Modified, Some(patch)),
            PullFile::new("logo.png".into(), ChangedStatus::Added, None),
        ],
    );
    assert_eq!(change.last_line(&range("a.rs", Side::Old)), Some(21));
    assert_eq!(change.last_line(&range("a.rs", Side::New)), Some(21));
    assert_eq!(change.last_line(&range("logo.png", Side::New)), None);
    assert_eq!(change.last_line(&range("other.rs", Side::New)), None);
}
