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
