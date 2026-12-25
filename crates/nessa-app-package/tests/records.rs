#![cfg(feature = "disposable-store")]

use std::{collections::BTreeMap, path::PathBuf};

use nessa_app_package::{
    read_record_value, verify_package, InstalledAppStore, RecordInputError, RecordKey,
    RecordPrefix, RecordValue, RecordWriter, StoreError, VerifiedPackage, MAX_PAGE_RECORDS,
    MAX_RECORD_KEY_BYTES,
};
use nessa_apps_core::record::{
    Cursor, Expected, RecordRefusal, MAX_RECORDS, MAX_RECORD_BYTES, MAX_SHELF_BYTES,
};
use nessa_apps_core::setup::SetupStep;
use nessa_apps_core::update::VersionTrust;
use nessa_types::app_identity::ExtensionAppId;
use serde_json::json;
use sha2::{Digest, Sha256};

fn private_database() -> (tempfile::TempDir, PathBuf) {
    let fixture = tempfile::tempdir().unwrap();
    let root = fixture.path().join("private");
    nessa_local_storage::create_directory(&root).unwrap();
    (fixture, root.join("installed.sqlite3"))
}

fn package(id: &str, version: &str) -> VerifiedPackage {
    let page = version.as_bytes().to_vec();
    let manifest = json!({
        "schemaVersion": 1, "appId": id, "packageVersion": version,
        "entrypoint": "index.html",
        "assets": [{
            "path": "index.html",
            "sizeBytes": page.len(),
            "sha256": hex::encode(Sha256::digest(&page)),
        }],
        "requestedCapabilities": ["records.change"],
    });
    verify_package(
        serde_json::to_vec(&manifest).unwrap(),
        BTreeMap::from([("index.html".into(), page)]),
    )
    .unwrap()
}

fn app(id: &str) -> ExtensionAppId {
    ExtensionAppId::new(id).unwrap()
}

fn key(text: &str) -> RecordKey {
    RecordKey::new(text).unwrap()
}

fn value(text: &str) -> RecordValue {
    read_record_value(text).unwrap()
}

fn put(store: &mut InstalledAppStore, id: &str, at: &str, json: &str) -> Result<u64, StoreError> {
    store.write_record(
        &app(id),
        &key(at),
        &value(json),
        Expected::Anything,
        &RecordWriter::App,
    )
}

fn keys(
    store: &mut InstalledAppStore,
    id: &str,
    prefix: &str,
    cursor: Option<Cursor>,
) -> Vec<String> {
    store
        .records(&app(id), &RecordPrefix::new(prefix).unwrap(), cursor)
        .unwrap()
        .records
        .into_iter()
        .map(|record| record.key)
        .collect()
}

#[test]
fn spec_plugrec_001_an_expected_revision_admits_one_of_two_writers() {
    let (_fixture, path) = private_database();
    let mut store = InstalledAppStore::open(&path).unwrap();
    store.install(&package("lab", "1.0.0")).unwrap();
    let first = put(&mut store, "lab", "experiments/a", "1").unwrap();
    let agent = RecordWriter::Agent {
        chat: "chat-1".into(),
    };
    let mut write = |json: &str| {
        store.write_record(
            &app("lab"),
            &key("experiments/a"),
            &value(json),
            Expected::At(first),
            &agent,
        )
    };
    let second = write("2").unwrap();
    assert!(second > first);
    assert!(matches!(
        write("3"),
        Err(StoreError::Record(RecordRefusal::Conflict { held: Some(held) })) if held == second
    ));
    let held = store
        .record(&app("lab"), &key("experiments/a"))
        .unwrap()
        .unwrap();
    assert_eq!((held.json.as_str(), held.revision), ("2", second));
    assert_eq!(held.writer, agent);
}

#[test]
fn spec_plugrec_002_a_cursor_answers_changes_and_restarts_after_a_deletion() {
    let (_fixture, path) = private_database();
    let mut store = InstalledAppStore::open(&path).unwrap();
    store.install(&package("lab", "1.0.0")).unwrap();
    put(&mut store, "lab", "experiments/a", "1").unwrap();
    put(&mut store, "lab", "experiments/b", "1").unwrap();
    put(&mut store, "lab", "experimentsX", "1").unwrap();
    let prefix = RecordPrefix::new("experiments/").unwrap();
    let page = store.records(&app("lab"), &prefix, None).unwrap();
    assert_eq!(page.records.len(), 2);
    assert!(!page.more && !page.restarted);

    put(&mut store, "lab", "experiments/a", "2").unwrap();
    assert_eq!(
        keys(&mut store, "lab", "experiments/", Some(page.cursor)),
        ["experiments/a"]
    );

    let mut delete = || {
        store
            .delete_record(&app("lab"), &key("experiments/b"), Expected::Anything)
            .unwrap()
    };
    assert_eq!(delete(), Some(2));
    assert_eq!(delete(), None);
    let restarted = store
        .records(&app("lab"), &prefix, Some(page.cursor))
        .unwrap();
    assert!(restarted.restarted);
    assert_eq!(restarted.records.len(), 1);
    assert!(
        !store
            .records(&app("lab"), &prefix, Some(restarted.cursor))
            .unwrap()
            .restarted
    );
}

#[test]
fn spec_plugrec_002_pages_carry_every_record_once() {
    let (_fixture, path) = private_database();
    let mut store = InstalledAppStore::open(&path).unwrap();
    store.install(&package("lab", "1.0.0")).unwrap();
    let wide = format!("\"{}\"", "\\\"".repeat(10 * 1024));
    put(&mut store, "lab", "wide/a", &wide).unwrap();
    put(&mut store, "lab", "wide/b", &wide).unwrap();
    for at in 0..=MAX_PAGE_RECORDS {
        put(&mut store, "lab", &format!("small/{at}"), "1").unwrap();
    }
    let everything = RecordPrefix::new("").unwrap();
    let mut seen = Vec::new();
    let mut sizes = Vec::new();
    let mut cursor = None;
    loop {
        let page = store.records(&app("lab"), &everything, cursor).unwrap();
        sizes.push(page.records.len());
        seen.extend(page.records.into_iter().map(|record| record.key));
        cursor = Some(page.cursor);
        if !page.more {
            break;
        }
    }
    assert_eq!(sizes[0], 1);
    assert!(sizes.len() > 2 && sizes.iter().all(|size| *size <= MAX_PAGE_RECORDS));
    let total = seen.len();
    seen.sort();
    seen.dedup();
    assert_eq!((seen.len(), total), (MAX_PAGE_RECORDS + 3, seen.len()));
}

#[test]
fn spec_plugrec_004_invalid_refused() {
    let long = "k".repeat(MAX_RECORD_KEY_BYTES + 1);
    let deep = vec!["a"; 17].join("/");
    for refused in ["", "/a", "a/", "a//b", "a b", "é", long.as_str(), &deep] {
        assert_eq!(RecordKey::new(refused), Err(RecordInputError::Key));
    }
    assert!(RecordKey::new(vec!["a"; 16].join("/")).is_ok());
    for refused in ["a", "/", "a//", "a b/"] {
        assert_eq!(RecordPrefix::new(refused), Err(RecordInputError::Prefix));
    }
    assert!(RecordPrefix::new("").is_ok());
    for refused in ["", "{", "1 2", "nope"] {
        assert_eq!(read_record_value(refused), Err(RecordInputError::Value));
    }
    for unreadable in [
        r#""\ud800""#.to_owned(),
        "1e999".to_owned(),
        format!("{}1{}", "[".repeat(129), "]".repeat(129)),
    ] {
        assert_eq!(
            read_record_value(unreadable.clone()),
            Err(RecordInputError::Value),
            "{unreadable}"
        );
    }
    let widest = format!("\"{}\"", "x".repeat(MAX_RECORD_BYTES as usize - 2));
    assert!(read_record_value(widest.clone()).is_ok());
    assert_eq!(
        read_record_value(widest + " "),
        Err(RecordInputError::TooLarge)
    );
}

#[test]
fn spec_plugrec_004_full_refused() {
    let (_fixture, path) = private_database();
    let mut store = InstalledAppStore::open(&path).unwrap();
    store.install(&package("lab", "1.0.0")).unwrap();
    store.install(&package("wide", "1.0.0")).unwrap();
    for at in 0..MAX_RECORDS {
        put(&mut store, "lab", &format!("r/{at}"), "1").unwrap();
    }
    assert!(matches!(
        put(&mut store, "lab", "r/more", "1"),
        Err(StoreError::Record(RecordRefusal::Full))
    ));
    assert!(store.record(&app("lab"), &key("r/more")).unwrap().is_none());
    put(&mut store, "lab", "r/0", "2").unwrap();

    let widest = format!("\"{}\"", "x".repeat(MAX_RECORD_BYTES as usize - 2));
    for at in 0..MAX_SHELF_BYTES / u64::from(MAX_RECORD_BYTES) {
        put(&mut store, "wide", &format!("r/{at}"), &widest).unwrap();
    }
    assert!(matches!(
        put(&mut store, "wide", "r/more", &widest),
        Err(StoreError::Record(RecordRefusal::Full))
    ));
}

#[test]
fn spec_plugrec_005_kept_over_update() {
    let (_fixture, path) = private_database();
    let mut store = InstalledAppStore::open(&path).unwrap();
    store
        .install_with(
            &package("lab", "1.0.0"),
            VersionTrust::Local,
            "install-1",
            &[],
            false,
        )
        .unwrap();
    store
        .record_step(
            &app("lab"),
            "install-1",
            SetupStep::Project,
            Some("ch_aaaaaaaaaa"),
        )
        .unwrap();
    store
        .record_step(&app("lab"), "install-1", SetupStep::Live, None)
        .unwrap();
    let written = put(&mut store, "lab", "experiments/a", "1").unwrap();
    store
        .update_with(&package("lab", "2.0.0"), "install-1", &[])
        .unwrap();
    drop(store);
    let mut store = InstalledAppStore::open(&path).unwrap();
    let held = store
        .record(&app("lab"), &key("experiments/a"))
        .unwrap()
        .unwrap();
    assert_eq!(held.revision, written);
    assert!(put(&mut store, "lab", "experiments/b", "1").unwrap() > written);
}

#[test]
fn spec_plugrec_005_gone_with_app() {
    let (_fixture, path) = private_database();
    let mut store = InstalledAppStore::open(&path).unwrap();
    store.install(&package("lab", "1.0.0")).unwrap();
    store.install(&package("notes", "1.0.0")).unwrap();
    put(&mut store, "lab", "experiments/a", "1").unwrap();
    put(&mut store, "notes", "experiments/a", "\"kept\"").unwrap();
    store.remove(&app("lab")).unwrap();
    assert!(matches!(
        put(&mut store, "lab", "experiments/b", "1"),
        Err(StoreError::NotInstalled)
    ));
    store.install(&package("lab", "1.0.0")).unwrap();
    assert!(keys(&mut store, "lab", "", None).is_empty());
    assert_eq!(keys(&mut store, "notes", "", None), ["experiments/a"]);
}

#[test]
fn spec_plugrec_002_a_cursor_from_before_a_reinstall_restarts() {
    let (_fixture, path) = private_database();
    let mut store = InstalledAppStore::open(&path).unwrap();
    store.install(&package("lab", "1.0.0")).unwrap();
    let everything = RecordPrefix::new("").unwrap();
    let empty = store.records(&app("lab"), &everything, None).unwrap();
    put(&mut store, "lab", "a", "1").unwrap();
    let first = store
        .records(&app("lab"), &everything, Some(empty.cursor))
        .unwrap();
    assert!(!first.restarted, "nothing was told before the first record");
    store.remove(&app("lab")).unwrap();
    store.install(&package("lab", "1.0.0")).unwrap();
    for key in ["b", "c"] {
        put(&mut store, "lab", key, "1").unwrap();
    }
    let again = store
        .records(&app("lab"), &everything, Some(first.cursor))
        .unwrap();
    assert!(again.restarted);
    assert_eq!(again.records.len(), 2);
}
