use super::*;

fn lf_newlines(text: &str) -> String {
    text.replace("\r\n", "\n")
}

#[test]
fn the_rendered_catalogue_matches_the_committed_document() {
    let limits = OperationalLimits::default();
    let session = SessionSettings::default();
    let rendered = render(&limits, &session);
    assert!(
        !rendered.contains('\r'),
        "UPDATE_LIMITS_DOC writes this rendering, and it is LF"
    );
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/limits.md");
    if std::env::var_os("UPDATE_LIMITS_DOC").is_some() {
        std::fs::write(path, &rendered).expect("rewrite docs/limits.md");
    }
    let committed = std::fs::read_to_string(path).unwrap_or_default();
    assert_eq!(
        lf_newlines(&committed),
        rendered,
        "docs/limits.md drifted; regenerate with UPDATE_LIMITS_DOC=1"
    );
}

#[test]
fn a_crlf_checkout_of_the_catalogue_is_not_drift() {
    let rendered = render(&OperationalLimits::default(), &SessionSettings::default());
    let checked_out = rendered.replace('\n', "\r\n");
    assert_ne!(checked_out, rendered);
    assert_eq!(lf_newlines(&checked_out), rendered);
}

#[test]
fn the_client_row_names_the_constant_and_does_not_copy_its_count() {
    let rendered = render(&OperationalLimits::default(), &SessionSettings::default());
    let row = rendered
        .lines()
        .find(|line| line.contains("client.preparing_attempts"))
        .expect("client row");
    assert!(row.contains("PREPARING_ATTEMPTS"));
    assert!(row.contains("the client's own"));
    assert!(!row.contains("| 4 |"));
    let foreground = rendered
        .lines()
        .find(|line| line.contains("client.foreground_sends"))
        .expect("foreground row");
    assert!(foreground.contains("FOREGROUND_SENDS"));
    assert!(foreground.contains("the client's own"));
    assert!(!foreground.contains("| 3 |"));
}

#[test]
fn effective_values_follow_the_owners() {
    let limits = OperationalLimits::default();
    let session = SessionSettings::default();
    let document = effective_json(&limits, &session, REVIEW_WAIT, ThreadLimits::default());
    let values = document.as_object().expect("object");
    assert_eq!(
        values.get("server.requests").and_then(|v| v.as_u64()),
        Some(count(limits.requests()))
    );
    assert_eq!(
        values
            .get("record.read_work_budget")
            .and_then(|v| v.as_u64()),
        Some(millis(limits.read_work_budget()))
    );
    assert_eq!(
        values.get("socket.record_slot").and_then(|v| v.as_u64()),
        Some(count(RECORD_SLOT))
    );
    for limit in catalogue() {
        assert!(
            values.contains_key(limit.id),
            "{} is in the catalogue and not in the effective values",
            limit.id
        );
    }
    let keys: Vec<_> = values.keys().cloned().collect();
    let mut sorted = keys.clone();
    sorted.sort();
    assert_eq!(keys, sorted);
}
