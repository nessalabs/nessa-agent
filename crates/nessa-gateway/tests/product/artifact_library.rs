use super::*;
use crate::conversation::application::ListedArtifact;
use nessa_protocol::conversation::domain::ConversationId;

fn row(seq: i64, name: &str) -> LibraryRow {
    LibraryRow {
        conversation: ConversationId::new("6f1c2c9e-5a0b-4b5e-9a39-7c2f1d0e8b11").unwrap(),
        seq,
        artifact: ListedArtifact {
            artifact: "0".repeat(32),
            name: name.to_owned(),
            name_folded: name.to_lowercase(),
            media_type: "text/markdown".to_owned(),
            size: 3,
            version: 1,
            digest: format!("sha256:{}", "a".repeat(64)),
            recorded_at_ms: 7,
            actor: ListedActor::Person,
            turn: None,
        },
        kind: Kind::Document,
        reach: LibraryReach::Own,
        channel: None,
        title: Some("A chat".to_owned()),
    }
}

fn page(rows: Vec<LibraryRow>, next: Option<i64>) -> LibraryPage {
    LibraryPage {
        incarnation: "f".repeat(32),
        rows,
        next,
        whole: true,
    }
}

#[test]
fn spec_library_007_a_page_stops_before_its_rows_pass_the_byte_budget_and_names_the_last_row() {
    let name = "n".repeat(250);
    let rows: Vec<LibraryRow> = (1..=200).rev().map(|seq| row(seq, &name)).collect();
    let answer = fitted(page(rows, None)).unwrap();
    assert!(answer.rows.len() < 200, "200 long rows do not fit one page");
    let used: usize = answer
        .rows
        .iter()
        .map(|row| serde_json::to_vec(row).unwrap().len() + 1)
        .sum();
    assert!(used <= LIBRARY_PAGE_BYTES);
    let next = answer.next.expect("a cut page names where the next starts");
    assert_eq!(next.seq, 200 - answer.rows.len() as u64 + 1);
    assert_eq!(next.incarnation, "f".repeat(32));
}

#[test]
fn spec_library_007_a_page_that_fits_keeps_the_walks_next() {
    let answer = fitted(page(vec![row(9, "a.md"), row(4, "b.md")], Some(4))).unwrap();
    assert_eq!(answer.rows.len(), 2);
    assert_eq!(answer.next.map(|next| next.seq), Some(4));
    assert_eq!(answer.rows[0].kind, ArtifactKind::Document);
    assert_eq!(answer.rows[0].publisher, ArtifactActorKind::Person);
    assert_eq!(answer.rows[0].chat_title.as_deref(), Some("A chat"));
    let last = fitted(page(vec![row(9, "a.md")], None)).unwrap();
    assert!(last.next.is_none());
}

#[test]
fn spec_library_004_every_wire_kind_is_one_library_kind() {
    for kind in Kind::ALL {
        assert_eq!(domain_kind(wire_kind(kind)), kind);
    }
}

#[test]
fn spec_library_007_a_limit_or_query_past_the_schema_bound_is_refused() {
    let params = |limit: Option<u64>, query: Option<String>| ArtifactLibraryParams {
        sort: ArtifactLibrarySort::Newest,
        cursor: None,
        limit,
        channel_id: None,
        reach: None,
        kind: None,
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
        assert!(matches!(
            ask(params(Some(limit), None)),
            Err(ConversationError::InvalidInput)
        ));
    }
    assert!(ask(params(None, Some("é".repeat(MAX_LIBRARY_QUERY_CHARS)))).is_ok());
    assert!(matches!(
        ask(params(None, Some("é".repeat(MAX_LIBRARY_QUERY_CHARS + 1)))),
        Err(ConversationError::InvalidInput)
    ));
    assert!(matches!(
        ask(ArtifactLibraryParams {
            channel_id: Some("not-a-channel".into()),
            ..params(None, None)
        }),
        Err(ConversationError::InvalidInput)
    ));
}
