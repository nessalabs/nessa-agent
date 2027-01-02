use super::*;

fn author() -> CommentAuthor {
    CommentAuthor {
        kind: CommentAuthorKind::Person,
        person: "ann".into(),
        surface: "desktop".into(),
        execution: None,
    }
}

fn reply(position: u64, bytes: usize) -> CommentReply {
    CommentReply {
        id: CommentId::from_bytes([position as u8; 16]),
        position,
        author: author(),
        text: CommentText::new("r".repeat(bytes)).unwrap(),
        created_at_ms: position,
    }
}

fn thread(position: u64, bytes: usize, replies: Vec<CommentReply>, count: usize) -> CommentThread {
    CommentThread {
        id: CommentId::from_bytes([position as u8; 16]),
        position,
        version: 1,
        anchor: None,
        author: author(),
        text: CommentText::new("t".repeat(bytes)).unwrap(),
        created_at_ms: position,
        replies,
        reply_count: count,
        resolved: false,
    }
}

fn wire_bytes(page: &ThreadPage) -> usize {
    page.threads
        .iter()
        .map(|thread| {
            thread.head_bytes()
                + thread
                    .replies
                    .iter()
                    .map(CommentReply::bytes)
                    .sum::<usize>()
        })
        .sum()
}

#[test]
fn a_page_stops_at_its_byte_budget_and_names_where_to_go_on() {
    let threads: Vec<CommentThread> = (1..=20)
        .map(|position| {
            thread(
                position,
                ArtifactCommentLimits::MAX_TEXT_BYTES,
                Vec::new(),
                0,
            )
        })
        .collect();
    let page = fill_thread_page(threads, false);
    assert!(wire_bytes(&page) <= ArtifactCommentLimits::PAGE_BYTES);
    assert!(page.threads.len() < 20);
    assert_eq!(page.next, page.threads.last().map(|thread| thread.position));
}

#[test]
fn a_whole_last_page_names_no_next_and_a_cut_short_read_does() {
    let small = || vec![thread(1, 10, Vec::new(), 0), thread(2, 10, Vec::new(), 0)];
    assert_eq!(fill_thread_page(small(), false).next, None);
    assert_eq!(fill_thread_page(small(), true).next, Some(2));
}

#[test]
fn a_thread_keeps_its_newest_replies_that_fit_and_names_the_earlier_ones() {
    let replies: Vec<CommentReply> = (1..=16)
        .map(|position| reply(position, ArtifactCommentLimits::MAX_TEXT_BYTES))
        .collect();
    let page = fill_thread_page(vec![thread(1, 10, replies, 50)], false);
    let kept = &page.threads[0].replies;
    assert!(wire_bytes(&page) <= ArtifactCommentLimits::PAGE_BYTES);
    assert!(kept.len() < 16);
    assert_eq!(kept.last().unwrap().position, 16);
    assert_eq!(page.threads[0].earlier(), Some(kept[0].position));
}

#[test]
fn a_thread_whose_replies_all_show_names_no_earlier() {
    let page = fill_thread_page(vec![thread(1, 10, vec![reply(1, 5)], 1)], false);
    assert_eq!(page.threads[0].earlier(), None);
}

#[test]
fn escaped_text_counts_at_its_escaped_size() {
    let escaped = "\u{1}".repeat(ArtifactCommentLimits::MAX_TEXT_BYTES);
    assert_eq!(
        json_text_bytes(&escaped),
        6 * ArtifactCommentLimits::MAX_TEXT_BYTES
    );
    assert_eq!(json_text_bytes("a\"\\\n"), 7);
}

#[test]
fn a_reply_page_is_oldest_first_and_names_older_replies_left() {
    let newest_first: Vec<CommentReply> = (1..=30)
        .rev()
        .map(|position| reply(position, ArtifactCommentLimits::MAX_TEXT_BYTES))
        .collect();
    let page = fill_reply_page(newest_first, false);
    let bytes: usize = page.replies.iter().map(CommentReply::bytes).sum();
    assert!(bytes <= ArtifactCommentLimits::PAGE_BYTES);
    assert_eq!(page.replies.last().unwrap().position, 30);
    assert_eq!(page.earlier, Some(page.replies[0].position));
    let all = fill_reply_page(vec![reply(2, 1), reply(1, 1)], false);
    assert_eq!(all.earlier, None);
    assert_eq!(all.replies[0].position, 1);
}

fn anchored(version: u32, quote: &str) -> CommentThread {
    let mut thread = thread(1, 10, Vec::new(), 0);
    thread.version = version;
    thread.anchor = Some(CommentAnchor::new(quote, "before ", " after").unwrap());
    thread
}

fn text(value: &str) -> VersionText {
    VersionText::Text(value.as_bytes().to_vec())
}

#[test]
fn an_anchor_is_taken_only_from_a_markdown_version_that_holds_it_with_its_context() {
    let anchor = CommentAnchor::new("quote", "before ", " after").unwrap();
    assert!(anchor_admitted(&anchor, &text("x before quote after y")));
    assert!(!anchor_admitted(&anchor, &text("x quote y")));
    assert!(!anchor_admitted(&anchor, &text("before quote")));
    assert!(!anchor_admitted(&anchor, &VersionText::Unanchorable));
    assert!(anchorable(ANCHORABLE_MEDIA_TYPE, 10));
    assert!(!anchorable("text/html", 10));
    assert!(!anchorable(
        ANCHORABLE_MEDIA_TYPE,
        ArtifactCommentLimits::MAX_ANCHORED_VERSION_BYTES + 1
    ));
    assert!(anchorable(
        ANCHORABLE_MEDIA_TYPE,
        ArtifactCommentLimits::MAX_ANCHORED_VERSION_BYTES
    ));
}

#[test]
fn a_thread_is_outdated_only_when_its_quote_left_a_newer_version() {
    let newest = 3;
    assert!(!outdated(
        &anchored(3, "gone"),
        newest,
        &text("nothing here")
    ));
    assert!(!outdated(
        &anchored(1, "kept"),
        newest,
        &text("still kept here")
    ));
    assert!(outdated(
        &anchored(1, "gone"),
        newest,
        &text("nothing here")
    ));
    assert!(outdated(
        &anchored(1, "kept"),
        newest,
        &VersionText::Unanchorable
    ));
    assert!(!outdated(&thread(1, 10, Vec::new(), 0), newest, &text("")));
}

#[test]
fn a_nul_is_refused_in_every_stored_text() {
    assert_eq!(CommentText::new("a\0b"), Err(CommentValueError::Text));
    assert_eq!(
        CommentText::new(" \u{feff}\n"),
        Err(CommentValueError::Text)
    );
    assert!(CommentText::new("\u{85}").is_ok());
    assert_eq!(
        CommentAnchor::new("a\0", "", "").map(|_| ()),
        Err(CommentValueError::Quote)
    );
    assert_eq!(
        CommentAnchor::new("a", "\0", "").map(|_| ()),
        Err(CommentValueError::Context)
    );
    assert_eq!(
        CommentAnchor::new("a", "", "\0").map(|_| ()),
        Err(CommentValueError::Context)
    );
}

#[test]
fn relpos_marks_unanchorable_outdated_and_counts_wire_bytes() {
    let plain = CommentAnchor::new("quote", "", "").unwrap();
    let with_relpos = plain
        .clone()
        .with_relative_positions(vec![1; 120], vec![2; 120])
        .unwrap();
    let make = |anchor| CommentThread {
        id: CommentId::from_bytes([1; 16]),
        position: 1,
        version: 1,
        anchor: Some(anchor),
        author: CommentAuthor {
            kind: CommentAuthorKind::Person,
            person: "ana".into(),
            surface: "desktop".into(),
            execution: None,
        },
        text: CommentText::new("note").unwrap(),
        created_at_ms: 1,
        replies: Vec::new(),
        reply_count: 0,
        resolved: false,
    };
    let t_plain = make(plain);
    let t_relpos = make(with_relpos);
    assert!(t_relpos.head_bytes() >= t_plain.head_bytes() + 320);
    assert!(!outdated(
        &t_relpos,
        2,
        &VersionText::Text(b"completely different".to_vec())
    ));
    assert!(outdated(&t_relpos, 2, &VersionText::Unanchorable));
}
