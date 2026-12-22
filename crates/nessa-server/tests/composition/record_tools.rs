use super::*;
use nessa_app_package::RecordPage;
use nessa_apps_core::record::MAX_RECORD_BYTES;

fn record(key: &str, json: String, revision: u64) -> AppRecord {
    AppRecord {
        key: key.into(),
        json,
        revision,
        writer: RecordWriter::App,
    }
}

fn code(result: Result<Request, Refused>) -> &'static str {
    match result {
        Ok(_) => "accepted",
        Err(refused) => refused.code,
    }
}

#[test]
fn spec_plugrec_006_a_tools_input_is_checked_before_anything_is_asked() {
    for (tool, arguments, expected) in [
        (WRITE, json!({"key": "a/b", "value": {"n": 1}}), "accepted"),
        (WRITE, json!({"key": "a/b", "value": null}), "accepted"),
        (WRITE, json!({"key": "a//b", "value": 1}), "invalid_key"),
        (WRITE, json!({"key": "a"}), "invalid_request"),
        (
            WRITE,
            json!({"key": "a", "value": "x".repeat(MAX_RECORD_BYTES as usize)}),
            "value_too_large",
        ),
        (READ, json!({"key": "a"}), "accepted"),
        (READ, json!({}), "invalid_request"),
        (LIST, json!({}), "accepted"),
        (LIST, json!({"prefix": "a"}), "invalid_prefix"),
        ("delete_record", json!({"key": "a"}), "invalid_request"),
    ] {
        assert_eq!(
            code(parsed(tool, arguments.clone())),
            expected,
            "{arguments}"
        );
    }
}

#[test]
fn spec_plugrec_006_a_long_list_is_cut_and_goes_on_from_its_last_record() {
    let wide = format!("\"{}\"", "x".repeat(20 * 1024));
    let found = |records: Vec<AppRecord>| RecordPage {
        records,
        cursor: Cursor {
            revision: 9,
            deletions: 2,
        },
        more: false,
        restarted: false,
    };
    let both = page(found(vec![
        record("a", wide.clone(), 3),
        record("b", wide.clone(), 9),
    ]))
    .unwrap_or_default();
    assert_eq!(both["records"].as_array().unwrap().len(), 1);
    assert_eq!(both["after"], json!({"revision": 3, "deletions": 2}));
    assert_eq!(both["more"], true);
    let rest = page(found(vec![record("b", wide, 9)])).unwrap_or_default();
    assert_eq!(rest["after"], json!({"revision": 9, "deletions": 2}));
    assert_eq!(rest["more"], false);
}

#[test]
fn spec_plugrec_006_a_record_names_the_chat_that_wrote_it() {
    let mut written = record("a", "{\"n\":1}".into(), 4);
    written.writer = RecordWriter::Agent {
        chat: "chat-1".into(),
    };
    assert_eq!(
        shown(&written).unwrap_or_default(),
        json!({"key": "a", "revision": 4, "value": {"n": 1}, "writtenBy": "chat-1"})
    );
}

#[test]
fn spec_plugrec_006_a_chat_reaches_the_records_of_the_app_it_was_made_for() {
    let apps = || {
        ["first", "lab", "last"]
            .map(|id| ExtensionAppId::new(id).unwrap())
            .to_vec()
    };
    let principal_of = |app: &ExtensionAppId| {
        PrincipalId::new(format!("app-{}", app.as_str())).map_err(|_| AppsError::StorageUnavailable)
    };
    for id in ["first", "lab", "last"] {
        let found = named_by(
            apps(),
            &PrincipalId::new(format!("app-{id}")).unwrap(),
            principal_of,
        )
        .unwrap();
        assert_eq!(found.unwrap().as_str(), id);
    }
    let owner = PrincipalId::new("owner").unwrap();
    assert_eq!(named_by(apps(), &owner, principal_of).unwrap(), None);
    assert!(named_by(apps(), &owner, |_| Err(AppsError::CredentialsUnavailable)).is_err());
}
