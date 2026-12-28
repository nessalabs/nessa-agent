use super::*;
use nessa_artifacts::domain::{CommentAnchor, CommentAuthor, CommentId, CommentThread};

fn thread(anchor: Option<CommentAnchor>, text: String) -> ShownThread {
    ShownThread {
        thread: CommentThread {
            id: CommentId::from_bytes([7; 16]),
            position: 1,
            version: 1,
            anchor,
            author: CommentAuthor {
                kind: CommentAuthorKind::Person,
                person: "person".into(),
                surface: "desktop".into(),
                execution: None,
            },
            text: CommentText::new(text).unwrap(),
            created_at_ms: 0,
            replies: Vec::new(),
            reply_count: 0,
            resolved: false,
        },
        outdated: false,
    }
}

#[test]
fn a_thread_too_long_for_one_answer_is_cut_to_fit() {
    let control = "\u{1}";
    let anchor = CommentAnchor::new(
        control.repeat(ArtifactCommentLimits::MAX_QUOTE_BYTES),
        control.repeat(ArtifactCommentLimits::MAX_CONTEXT_CHARS),
        control.repeat(ArtifactCommentLimits::MAX_CONTEXT_CHARS),
    )
    .unwrap();
    let long = thread(
        Some(anchor),
        control.repeat(ArtifactCommentLimits::MAX_TEXT_BYTES),
    );
    assert!(!super::super::conversation_tools::fits(
        &json!({"threads": [thread_value(&long, &[], None)]})
    ));
    let shown = fitted_thread(&long);
    assert!(super::super::conversation_tools::fits(
        &json!({"threads": [&shown]})
    ));
    assert_eq!(shown["cut"], true);
    assert!(!shown["text"].as_str().unwrap().is_empty());
    assert!(shown["anchor"]["quote"]
        .as_str()
        .unwrap()
        .chars()
        .all(|each| each == '\u{1}'));
}

#[test]
fn a_thread_that_fits_is_not_cut() {
    let shown = fitted_thread(&thread(None, "Why one?".into()));
    assert_eq!(shown["text"], "Why one?");
    assert!(shown.get("cut").is_none());
}
