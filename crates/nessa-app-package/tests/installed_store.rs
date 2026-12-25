#![cfg(feature = "disposable-store")]

use std::{collections::BTreeMap, path::PathBuf};

use nessa_app_package::{
    verify_package, AssetIntegrityError, InstalledAppStore, PackageError, StoreError,
    VerifiedPackage,
};
use nessa_apps_core::source::AppSource;
use nessa_local_database::rusqlite::{params, Connection};
use nessa_types::app_identity::ExtensionAppId;
use serde_json::json;
use sha2::{Digest, Sha256};

fn private_database() -> (tempfile::TempDir, PathBuf) {
    let fixture = tempfile::tempdir().unwrap();
    let root = fixture.path().join("private");
    nessa_local_storage::create_directory(&root).unwrap();
    (fixture, root.join("installed.sqlite3"))
}

fn package(id: &str, contents: Vec<u8>) -> VerifiedPackage {
    package_with_version(id, "1.0.0", contents)
}

fn package_with_version(id: &str, version: &str, contents: Vec<u8>) -> VerifiedPackage {
    let bytes = BTreeMap::from([
        ("index.html".into(), contents),
        ("static/style.css".into(), b"body{}".to_vec()),
    ]);
    let declarations = bytes.iter().map(|(path, data)| {
        json!({"path":path,"sizeBytes":data.len(),"sha256":hex::encode(Sha256::digest(data))})
    }).collect::<Vec<_>>();
    let manifest = json!({
        "schemaVersion":1, "appId":id, "packageVersion":version,
        "entrypoint":"index.html", "assets":declarations, "requestedCapabilities":["sessions.read"]
    });
    verify_package(serde_json::to_vec(&manifest).unwrap(), bytes).unwrap()
}

fn with_source(package: &VerifiedPackage) -> VerifiedPackage {
    let mut manifest: serde_json::Value =
        serde_json::from_slice(package.manifest().json()).unwrap();
    manifest["source"] = json!("apps.example.com");
    verify_package(
        serde_json::to_vec(&manifest).unwrap(),
        package
            .assets()
            .map(|(path, bytes)| (path.into(), bytes.to_vec()))
            .collect(),
    )
    .unwrap()
}

#[test]
fn installs_two_applications_and_reopens_the_same_verified_bytes() {
    let (_fixture, path) = private_database();
    let calendar = package("calendar", vec![b'x'; 65_537]);
    let notes = package("notes", b"notes".to_vec());
    let mut store = InstalledAppStore::open(&path).unwrap();
    assert!(store.load(calendar.manifest().app_id()).unwrap().is_none());
    store.install(&calendar).unwrap();
    store.install(&notes).unwrap();
    let replacement = package("calendar", b"replacement".to_vec());
    assert!(matches!(
        store.install(&replacement),
        Err(StoreError::AlreadyInstalled)
    ));
    drop(store);

    let mut store = InstalledAppStore::open(&path).unwrap();
    for expected in [calendar, notes] {
        let loaded = store.load(expected.manifest().app_id()).unwrap().unwrap();
        assert_eq!(loaded.manifest().json(), expected.manifest().json());
        assert_eq!(
            loaded.assets().collect::<Vec<_>>(),
            expected.assets().collect::<Vec<_>>()
        );
    }
}

#[test]
fn loads_expected_and_empty_asset_lengths() {
    let (_fixture, path) = private_database();
    let mut store = InstalledAppStore::open(&path).unwrap();
    for (id, bytes) in [("with-content", b"abc".as_slice()), ("empty", b"")] {
        let verified = package(id, bytes.to_vec());
        store.install(&verified).unwrap();
        let loaded = store.load(verified.manifest().app_id()).unwrap().unwrap();
        assert_eq!(loaded.asset("index.html"), Some(bytes));
    }
}

#[test]
fn rejects_length_metadata_that_differs_from_the_manifest() {
    let (_fixture, path) = private_database();
    let expected = package("calendar", b"abc".to_vec());
    let app = expected.manifest().app_id();
    let mut store = InstalledAppStore::open(&path).unwrap();
    store.install(&expected).unwrap();
    let fixture_writer = Connection::open(&path).unwrap();

    for bytes in [b"".as_slice(), b"ab", b"abcd"] {
        fixture_writer
            .execute(
                "UPDATE installed_app_assets SET bytes = ?1
                 WHERE app_id = ?2 AND path = 'index.html'",
                params![bytes, app.as_str()],
            )
            .unwrap();
        assert!(matches!(
            store.load(app),
            Err(StoreError::InvalidPackage(PackageError::AssetIntegrity(
                AssetIntegrityError::LengthMismatch
            )))
        ));
    }
}

#[test]
fn rejects_missing_or_undeclared_asset_metadata() {
    let (_fixture, path) = private_database();
    let expected = package("calendar", b"abc".to_vec());
    let app = expected.manifest().app_id();
    let mut store = InstalledAppStore::open(&path).unwrap();
    store.install(&expected).unwrap();
    let fixture_writer = Connection::open(&path).unwrap();
    fixture_writer
        .execute(
            "DELETE FROM installed_app_assets WHERE app_id = ?1 AND path = 'index.html'",
            [app.as_str()],
        )
        .unwrap();
    assert!(matches!(
        store.load(app),
        Err(StoreError::InvalidPackage(PackageError::MissingAsset))
    ));
    fixture_writer
        .execute(
            "INSERT INTO installed_app_assets (app_id, path, bytes) VALUES (?1, ?2, ?3)",
            params![app.as_str(), "other.html", b"abc"],
        )
        .unwrap();
    assert!(matches!(
        store.load(app),
        Err(StoreError::InvalidPackage(PackageError::UndeclaredAsset))
    ));
    let long_path = "a".repeat(nessa_app_package::MAX_PATH_BYTES + 1);
    fixture_writer
        .execute(
            "UPDATE installed_app_assets SET path = ?1
             WHERE app_id = ?2 AND path = 'other.html'",
            params![long_path, app.as_str()],
        )
        .unwrap();
    assert!(matches!(
        store.load(app),
        Err(StoreError::InvalidPackage(PackageError::InvalidPath))
    ));
}

#[test]
fn rejects_tampering_on_reopen_and_preserves_the_other_application() {
    let (_fixture, path) = private_database();
    let calendar = package("calendar", b"abc".to_vec());
    let notes = package("notes", b"notes".to_vec());
    let mut store = InstalledAppStore::open(&path).unwrap();
    store.install(&calendar).unwrap();
    store.install(&notes).unwrap();
    drop(store);

    for (tampered, reason) in [
        (b"axc".as_slice(), AssetIntegrityError::DigestMismatch),
        (b"abcd".as_slice(), AssetIntegrityError::LengthMismatch),
    ] {
        let connection = Connection::open(&path).unwrap();
        connection.execute("UPDATE installed_app_assets SET bytes = ?1 WHERE app_id = 'calendar' AND path = 'index.html'", [tampered]).unwrap();
        drop(connection);

        let mut store = InstalledAppStore::open(&path).unwrap();
        assert!(matches!(
            store.load(calendar.manifest().app_id()),
            Err(StoreError::InvalidPackage(PackageError::AssetIntegrity(error))) if error == reason
        ));
        assert_eq!(
            store
                .load(notes.manifest().app_id())
                .unwrap()
                .unwrap()
                .asset("index.html"),
            Some(b"notes".as_slice())
        );
    }
}

#[test]
fn rolls_back_a_failed_asset_insert_before_reopen() {
    let (_fixture, path) = private_database();
    let notes = package("notes", b"notes".to_vec());
    let calendar = package("calendar", b"calendar".to_vec());
    let mut store = InstalledAppStore::open(&path).unwrap();
    store.install(&notes).unwrap();
    let connection = Connection::open(&path).unwrap();
    connection
        .execute_batch(
            "CREATE TRIGGER refuse_stylesheet BEFORE INSERT ON installed_app_assets
         WHEN NEW.app_id = 'calendar' AND NEW.path = 'static/style.css'
         BEGIN SELECT RAISE(ABORT, 'fixture interruption'); END;",
        )
        .unwrap();
    drop(connection);

    assert!(matches!(
        store.install(&calendar),
        Err(StoreError::Database(_))
    ));
    drop(store);
    let connection = Connection::open(&path).unwrap();
    connection
        .execute_batch("DROP TRIGGER refuse_stylesheet")
        .unwrap();
    drop(connection);
    let mut store = InstalledAppStore::open(&path).unwrap();
    assert!(store.load(calendar.manifest().app_id()).unwrap().is_none());
    assert!(store.load(notes.manifest().app_id()).unwrap().is_some());
    let connection = Connection::open(&path).unwrap();
    let stranded: i64 = connection
        .query_row(
            "SELECT count(*) FROM installed_app_assets WHERE app_id = ?1",
            ["calendar"],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(stranded, 0);
}

#[test]
fn refuses_a_manifest_bound_to_a_different_app_identity() {
    let (_fixture, path) = private_database();
    let calendar = package("calendar", b"abc".to_vec());
    let notes = package("notes", b"abc".to_vec());
    let mut store = InstalledAppStore::open(&path).unwrap();
    store.install(&calendar).unwrap();
    drop(store);
    let connection = Connection::open(&path).unwrap();
    connection
        .execute(
            "UPDATE installed_apps SET manifest = ?1 WHERE app_id = 'calendar'",
            params![notes.manifest().json()],
        )
        .unwrap();
    drop(connection);

    let mut store = InstalledAppStore::open(&path).unwrap();
    let id = ExtensionAppId::new("calendar").unwrap();
    assert!(matches!(
        store.load(&id),
        Err(StoreError::AppIdentityMismatch)
    ));
    assert!(matches!(
        store.inventory(),
        Err(StoreError::AppIdentityMismatch)
    ));
}

#[test]
fn inventory_is_ordered_and_removal_matches_the_exact_id() {
    let (_fixture, path) = private_database();
    let left = package("calendar", b"calendar".to_vec());
    let right = package_with_version("calendar-work", "2.3.4", b"work".to_vec());
    let missing = ExtensionAppId::new("cal").unwrap();
    let mut store = InstalledAppStore::open(&path).unwrap();
    assert!(store.inventory().unwrap().is_empty());

    store.install(&right).unwrap();
    store.install(&left).unwrap();
    let inventory = store.inventory().unwrap();
    assert_eq!(
        inventory
            .iter()
            .map(|app| (app.app_id().as_str(), app.package_version()))
            .collect::<Vec<_>>(),
        [("calendar", "1.0.0"), ("calendar-work", "2.3.4")]
    );
    assert!(matches!(
        store.remove(&missing),
        Err(StoreError::NotInstalled)
    ));
    store.remove(left.manifest().app_id()).unwrap();
    assert!(matches!(
        store.remove(left.manifest().app_id()),
        Err(StoreError::NotInstalled)
    ));
    drop(store);

    let mut store = InstalledAppStore::open(&path).unwrap();
    assert!(store.load(left.manifest().app_id()).unwrap().is_none());
    let retained = store.load(right.manifest().app_id()).unwrap().unwrap();
    assert_eq!(retained.manifest().json(), right.manifest().json());
    assert_eq!(
        retained.assets().collect::<Vec<_>>(),
        right.assets().collect::<Vec<_>>()
    );
    let connection = Connection::open(&path).unwrap();
    let remaining_assets: i64 = connection
        .query_row(
            "SELECT count(*) FROM installed_app_assets WHERE app_id = ?1",
            [left.manifest().app_id().as_str()],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(remaining_assets, 0);
}

#[test]
fn interrupted_removal_rolls_back_the_asset_delete() {
    let (_fixture, path) = private_database();
    let app = package("calendar", b"calendar".to_vec());
    let mut store = InstalledAppStore::open(&path).unwrap();
    store.install(&app).unwrap();
    let connection = Connection::open(&path).unwrap();
    connection
        .execute_batch(
            "CREATE TRIGGER refuse_removal BEFORE DELETE ON installed_apps
         WHEN OLD.app_id = 'calendar'
         BEGIN SELECT RAISE(ABORT, 'fixture interruption'); END;",
        )
        .unwrap();
    drop(connection);

    assert!(matches!(
        store.remove(app.manifest().app_id()),
        Err(StoreError::Database(_))
    ));
    drop(store);
    let connection = Connection::open(&path).unwrap();
    connection
        .execute_batch("DROP TRIGGER refuse_removal")
        .unwrap();
    drop(connection);
    let mut store = InstalledAppStore::open(&path).unwrap();
    let retained = store.load(app.manifest().app_id()).unwrap().unwrap();
    assert_eq!(
        retained.assets().collect::<Vec<_>>(),
        app.assets().collect::<Vec<_>>()
    );
}

#[test]
fn inventory_distinguishes_empty_corrupt_and_unavailable_storage() {
    let (_fixture, path) = private_database();
    let app = package("calendar", b"calendar".to_vec());
    let mut store = InstalledAppStore::open(&path).unwrap();
    assert!(store.inventory().unwrap().is_empty());
    store.install(&app).unwrap();
    let connection = Connection::open(&path).unwrap();
    connection
        .execute(
            "UPDATE installed_apps SET manifest = ?1 WHERE app_id = ?2",
            params![b"{}".as_slice(), app.manifest().app_id().as_str()],
        )
        .unwrap();
    assert!(matches!(
        store.inventory(),
        Err(StoreError::InvalidPackage(PackageError::MalformedManifest))
    ));

    connection
        .execute_batch("DROP TABLE installed_app_setup; DROP TABLE installed_app_mounts; DROP TABLE installed_app_assets; DROP TABLE installed_apps;")
        .unwrap();
    assert!(matches!(store.inventory(), Err(StoreError::Database(_))));
}

#[test]
fn opening_a_missing_private_parent_returns_unavailable() {
    let fixture = tempfile::tempdir().unwrap();
    let path = fixture.path().join("missing").join("installed.sqlite3");
    assert!(matches!(
        InstalledAppStore::open(&path),
        Err(StoreError::Open(_))
    ));
    assert!(!path.exists());
}

#[test]
fn inventory_refuses_an_oversized_stored_app_identity() {
    let (_fixture, path) = private_database();
    let store = InstalledAppStore::open(&path).unwrap();
    let connection = Connection::open(&path).unwrap();
    let id = "a".repeat(nessa_types::app_identity::MAX_EXTENSION_APP_ID_BYTES + 1);
    connection
        .execute(
            "INSERT INTO installed_apps (app_id, manifest) VALUES (?1, ?2)",
            params![id, b"{}".as_slice()],
        )
        .unwrap();
    assert!(matches!(
        store.inventory(),
        Err(StoreError::InvalidStoredAppId)
    ));
}

#[test]
fn inventory_and_load_refuse_oversized_stored_manifests() {
    let (_fixture, path) = private_database();
    let mut store = InstalledAppStore::open(&path).unwrap();
    let id = ExtensionAppId::new("calendar").unwrap();
    let connection = Connection::open(&path).unwrap();
    connection
        .execute(
            "INSERT INTO installed_apps (app_id, manifest) VALUES (?1, zeroblob(?2))",
            params![
                id.as_str(),
                nessa_app_package::MAX_MANIFEST_BYTES as i64 + 1
            ],
        )
        .unwrap();
    assert!(matches!(
        store.inventory(),
        Err(StoreError::InvalidPackage(PackageError::ManifestTooLarge))
    ));
    assert!(matches!(
        store.load(&id),
        Err(StoreError::InvalidPackage(PackageError::ManifestTooLarge))
    ));
}

#[test]
fn refuses_an_unrelated_database_of_any_version_before_changing_journal_mode() {
    use nessa_local_database::OpenError;
    for version in [1, 10] {
        let (_fixture, path) = private_database();
        let _private =
            nessa_local_storage::open(&path, nessa_local_storage::OpenMode::OpenOrCreate).unwrap();
        let connection = Connection::open(&path).unwrap();
        connection
            .execute_batch(&format!(
                "CREATE TABLE unrelated (value TEXT); PRAGMA user_version={version}; PRAGMA journal_mode=WAL;",
            ))
            .unwrap();
        drop(connection);

        let Err(StoreError::Open(refused)) = InstalledAppStore::open(&path) else {
            panic!("an unrelated database opened");
        };
        assert!(
            match version {
                10 => matches!(refused, OpenError::Damaged(_)),
                _ => matches!(refused, OpenError::Upgrade { from: 5, .. }),
            },
            "{refused:?}"
        );
        let connection = Connection::open(&path).unwrap();
        let read = |pragma: &str| -> String {
            connection
                .query_row(&format!("SELECT * FROM pragma_{pragma}"), [], |row| {
                    Ok(match row.get_ref(0)? {
                        nessa_local_database::rusqlite::types::ValueRef::Integer(held) => {
                            held.to_string()
                        }
                        held => held.as_str().unwrap().to_owned(),
                    })
                })
                .unwrap()
        };
        assert_eq!(read("journal_mode"), "wal");
        assert_eq!(read("user_version"), version.to_string());
    }
}

#[test]
fn spec_mntapp_002_store_v1_to_v2_upgrade() {
    let (_fixture, path) = private_database();
    let _private =
        nessa_local_storage::open(&path, nessa_local_storage::OpenMode::OpenOrCreate).unwrap();
    let notes = package("notes", b"<h1>v1</h1>".to_vec());
    let connection = Connection::open(&path).unwrap();
    connection
        .execute_batch(
            "CREATE TABLE installed_apps (
    app_id TEXT PRIMARY KEY NOT NULL,
    manifest BLOB NOT NULL
) STRICT;

CREATE TABLE installed_app_assets (
    app_id TEXT NOT NULL REFERENCES installed_apps(app_id),
    path TEXT NOT NULL,
    bytes BLOB NOT NULL,
    PRIMARY KEY (app_id, path)
) STRICT;

PRAGMA user_version = 1;",
        )
        .unwrap();
    connection
        .execute(
            "INSERT INTO installed_apps (app_id, manifest) VALUES (?1, ?2)",
            params![notes.manifest().app_id().as_str(), notes.manifest().json()],
        )
        .unwrap();
    for (asset_path, bytes) in notes.assets() {
        connection
            .execute(
                "INSERT INTO installed_app_assets (app_id, path, bytes) VALUES (?1, ?2, ?3)",
                params![notes.manifest().app_id().as_str(), asset_path, bytes],
            )
            .unwrap();
    }
    drop(connection);

    let mut store = InstalledAppStore::open(&path).unwrap();
    let listed = store.inventory().unwrap();
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].app_id(), notes.manifest().app_id());
    assert!(!listed[0].mounted_sidebar());
    assert!(store.load(notes.manifest().app_id()).unwrap().is_some());

    let pinned = store.set_mounted(notes.manifest().app_id(), true).unwrap();
    assert!(pinned.mounted_sidebar());
    let listed_after = store.inventory().unwrap();
    assert!(listed_after[0].mounted_sidebar());
    assert!(store.team_rules().is_ok());

    let connection = Connection::open(&path).unwrap();
    let version: i64 = connection
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .unwrap();
    assert_eq!(version, 10);
}

#[test]
fn spec_mntapp_002_set_mounted_and_uninstall() {
    let (_fixture, path) = private_database();
    let notes = package("notes", b"<h1>notes</h1>".to_vec());
    let missing = ExtensionAppId::new("missing-app").unwrap();
    let mut store = InstalledAppStore::open(&path).unwrap();
    store.install(&notes).unwrap();

    assert!(matches!(
        store.set_mounted(&missing, true),
        Err(StoreError::NotInstalled)
    ));

    let pinned = store.set_mounted(notes.manifest().app_id(), true).unwrap();
    assert!(pinned.mounted_sidebar());
    let pinned_again = store.set_mounted(notes.manifest().app_id(), true).unwrap();
    assert!(pinned_again.mounted_sidebar());

    let unpinned = store.set_mounted(notes.manifest().app_id(), false).unwrap();
    assert!(!unpinned.mounted_sidebar());

    store.set_mounted(notes.manifest().app_id(), true).unwrap();
    store.remove(notes.manifest().app_id()).unwrap();

    let connection = Connection::open(&path).unwrap();
    let mount_rows: i64 = connection
        .query_row(
            "SELECT count(*) FROM installed_app_mounts WHERE app_id = ?1",
            ["notes"],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(mount_rows, 0);

    store.install(&notes).unwrap();
    let reinstalled = store.inventory().unwrap();
    assert_eq!(reinstalled.len(), 1);
    assert!(!reinstalled[0].mounted_sidebar());
}

#[test]
fn spec_plugin_013_setup_resumes_from_its_recorded_step() {
    use nessa_apps_core::setup::SetupStep;
    use nessa_apps_core::update::VersionTrust;
    let (_fixture, path) = private_database();
    let notes = package("notes", b"<p>notes</p>".to_vec());
    let id = notes.manifest().app_id().clone();
    let mut store = InstalledAppStore::open(&path).unwrap();
    store
        .install_with(&notes, VersionTrust::MadeByNessa, "install-1", &[], false)
        .unwrap();
    let started = store.setup(&id).unwrap().unwrap();
    assert_eq!(started.step, SetupStep::Row);
    assert_eq!(started.trust, VersionTrust::MadeByNessa);
    assert!(matches!(
        store.record_step(&id, "install-1", SetupStep::Live, None),
        Err(StoreError::StepOutOfOrder)
    ));
    store
        .record_step(&id, "install-1", SetupStep::Project, Some("ch_aaaaaaaaaa"))
        .unwrap();
    drop(store);

    let mut store = InstalledAppStore::open(&path).unwrap();
    let resumed = store.setup(&id).unwrap().unwrap();
    assert_eq!(resumed.step, SetupStep::Project);
    assert_eq!(resumed.project_id.as_deref(), Some("ch_aaaaaaaaaa"));
    let live = store
        .record_step(&id, "install-1", SetupStep::Live, None)
        .unwrap();
    assert!(live.step.is_live());
}

#[test]
fn spec_plugin_008_a_retried_step_keeps_the_first_project() {
    use nessa_apps_core::setup::SetupStep;
    let (_fixture, path) = private_database();
    let notes = package("notes", b"<p>notes</p>".to_vec());
    let id = notes.manifest().app_id().clone();
    let mut store = InstalledAppStore::open(&path).unwrap();
    store.install(&notes).unwrap();
    let install = store.setup(&id).unwrap().unwrap().install_id;
    store
        .record_step(&id, &install, SetupStep::Project, Some("ch_aaaaaaaaaa"))
        .unwrap();
    let again = store
        .record_step(&id, &install, SetupStep::Project, Some("ch_bbbbbbbbbb"))
        .unwrap();
    assert_eq!(again.project_id.as_deref(), Some("ch_aaaaaaaaaa"));
}

#[test]
fn spec_plugin_013_a_step_of_a_replaced_install_is_refused() {
    use nessa_apps_core::setup::SetupStep;
    let (_fixture, path) = private_database();
    let notes = package("notes", b"<p>notes</p>".to_vec());
    let id = notes.manifest().app_id().clone();
    let mut store = InstalledAppStore::open(&path).unwrap();
    store
        .install_with(
            &notes,
            nessa_apps_core::update::VersionTrust::Local,
            "install-1",
            &[],
            false,
        )
        .unwrap();
    store.remove(&id).unwrap();
    store
        .install_with(
            &notes,
            nessa_apps_core::update::VersionTrust::Local,
            "install-2",
            &[],
            false,
        )
        .unwrap();
    assert!(matches!(
        store.record_step(&id, "install-1", SetupStep::Project, Some("ch_aaaaaaaaaa")),
        Err(StoreError::NotInstalled)
    ));
    let current = store.setup(&id).unwrap().unwrap();
    assert_eq!(current.step, SetupStep::Row);
    assert_eq!(current.project_id, None);
}

#[test]
fn spec_plugin_011_removal_leaves_no_setup() {
    use nessa_apps_core::setup::SetupStep;
    let (_fixture, path) = private_database();
    let notes = package("notes", b"<p>notes</p>".to_vec());
    let id = notes.manifest().app_id().clone();
    let mut store = InstalledAppStore::open(&path).unwrap();
    store.install(&notes).unwrap();
    let install = store.setup(&id).unwrap().unwrap().install_id;
    store
        .record_step(&id, &install, SetupStep::Project, Some("ch_aaaaaaaaaa"))
        .unwrap();
    assert_eq!(store.bump_generation(&id).unwrap().get(), 1);
    store.remove(&id).unwrap();
    assert!(store.setup(&id).unwrap().is_none());
    store
        .install_with(
            &notes,
            nessa_apps_core::update::VersionTrust::Local,
            "install-2",
            &["sessions.change"],
            true,
        )
        .unwrap();
    assert!(
        store.inventory().unwrap()[0].mounted_sidebar(),
        "the sheet's pin is kept with the row"
    );
    let fresh = store.setup(&id).unwrap().unwrap();
    assert_eq!(fresh.install_id, "install-2");
    assert_eq!(
        fresh.turned_off,
        ["sessions.change"],
        "what setup turned off is kept with the row"
    );
    assert_eq!(fresh.step, SetupStep::Row);
    assert_eq!(fresh.project_id, None);
    assert_eq!(fresh.generation.get(), 0);
}

#[test]
fn spec_plugin_002_a_permission_change_moves_the_generation() {
    let (_fixture, path) = private_database();
    let notes = package("notes", b"<p>notes</p>".to_vec());
    let id = notes.manifest().app_id().clone();
    let mut store = InstalledAppStore::open(&path).unwrap();
    store.install(&notes).unwrap();
    let off = store.set_turned_off(&id, &["issues.change"]).unwrap();
    assert_eq!(off.turned_off, vec!["issues.change".to_owned()]);
    assert_eq!(off.generation.get(), 1);
    let on = store.set_turned_off(&id, &[]).unwrap();
    assert!(on.turned_off.is_empty());
    assert_eq!(on.generation.get(), 2);
}

#[test]
fn spec_plugin_005_an_update_keeps_the_install_and_moves_the_generation() {
    use nessa_apps_core::setup::SetupStep;
    use nessa_apps_core::update::VersionTrust;
    let (_fixture, path) = private_database();
    let notes = package("notes", b"<p>notes</p>".to_vec());
    let next = package_with_version("notes", "1.1.0", b"<p>notes 2</p>".to_vec());
    let id = notes.manifest().app_id().clone();
    let mut store = InstalledAppStore::open(&path).unwrap();
    store
        .install_with(
            &notes,
            VersionTrust::Local,
            "install-1",
            &["sessions.read"],
            true,
        )
        .unwrap();
    store
        .record_step(&id, "install-1", SetupStep::Project, Some("ch_aaaaaaaaaa"))
        .unwrap();
    store
        .record_step(&id, "install-1", SetupStep::Live, None)
        .unwrap();
    assert!(matches!(
        store.update_with(&next, "install-2", &[]),
        Err(StoreError::NotInstalled)
    ));
    assert_eq!(
        store.load(&id).unwrap().unwrap().digest(),
        notes.digest(),
        "a refused update keeps the bytes"
    );
    let updated = store
        .update_with(&next, "install-1", &["sessions.read"])
        .unwrap();
    assert_eq!(updated.install_id, "install-1");
    assert_eq!(updated.step, SetupStep::Live);
    assert_eq!(updated.project_id.as_deref(), Some("ch_aaaaaaaaaa"));
    assert_eq!(updated.generation.get(), 1);
    assert_eq!(
        updated.trust,
        VersionTrust::Local,
        "an app keeps the trust it was installed under"
    );
    assert_eq!(updated.turned_off, ["sessions.read"]);
    drop(store);

    let mut store = InstalledAppStore::open(&path).unwrap();
    let loaded = store.load(&id).unwrap().unwrap();
    assert_eq!(loaded.digest(), next.digest());
    assert_eq!(loaded.manifest().package_version(), "1.1.0");
    assert!(
        store.inventory().unwrap()[0].mounted_sidebar(),
        "where the person put the app stays where it is"
    );
    assert!(matches!(
        store.update_with(&notes, "install-1", &[]),
        Ok(setup) if setup.generation.get() == 2
    ));
}

fn approved_assets(path: &std::path::Path) -> i64 {
    Connection::open(path)
        .unwrap()
        .query_row(
            "SELECT count(*) FROM team_approved_package_assets",
            [],
            |row| row.get(0),
        )
        .unwrap()
}

#[test]
fn spec_plugin_018_an_approval_keeps_its_bytes_as_one_record() {
    let (_fixture, path) = private_database();
    let mut store = InstalledAppStore::open(&path).unwrap();
    let notes = package("notes", b"<h1>v1</h1>".to_vec());
    let app = notes.manifest().app_id().clone();
    let digest = notes.digest();
    assert!(!store.approve(&notes).unwrap());
    assert!(store.approve(&notes).unwrap());
    let rules = store.team_rules().unwrap();
    assert_eq!(
        rules.approved().collect::<Vec<_>>(),
        vec![(&app, digest.as_str())]
    );
    let manifests = store.approved_manifests().unwrap();
    assert_eq!(manifests.len(), 1);
    assert_eq!(manifests[0].digest(), digest);
    let loaded = store.load_approved(&app, &digest).unwrap().unwrap();
    assert_eq!(loaded.digest(), digest);
    assert_eq!(loaded.asset("index.html"), notes.asset("index.html"));
    assert!(store
        .load_approved(&app, &"0".repeat(64))
        .unwrap()
        .is_none());
    assert_eq!(approved_assets(&path), 2);
}

#[test]
fn spec_plugin_018_withdrawal_drops_bytes() {
    let (_fixture, path) = private_database();
    let mut store = InstalledAppStore::open(&path).unwrap();
    let notes = package("notes", b"<h1>v1</h1>".to_vec());
    let app = notes.manifest().app_id().clone();
    let digest = notes.digest();
    store.approve(&notes).unwrap();
    assert!(store.withdraw(&app, &digest).unwrap());
    assert!(!store.withdraw(&app, &digest).unwrap());
    assert_eq!(store.team_rules().unwrap().approved().count(), 0);
    assert!(store.approved_manifests().unwrap().is_empty());
    assert!(store.load_approved(&app, &digest).unwrap().is_none());
    assert_eq!(approved_assets(&path), 0);
}

#[test]
fn spec_plugin_018_approvals_past_their_bound_are_refused() {
    let (_fixture, path) = private_database();
    let mut store = InstalledAppStore::open(&path).unwrap();
    for index in 0..nessa_app_package::MAX_APPROVED_VERSIONS {
        store
            .approve(&package("notes", format!("<h1>{index}</h1>").into_bytes()))
            .unwrap();
    }
    let past = package("notes", b"<h1>past</h1>".to_vec());
    assert!(matches!(
        store.approve(&past),
        Err(StoreError::TeamRulesFull)
    ));
    assert!(store
        .load_approved(past.manifest().app_id(), &past.digest())
        .unwrap()
        .is_none());
}

#[test]
fn spec_plugin_018_changed_approved_bytes_are_refused_on_load() {
    let (_fixture, path) = private_database();
    let mut store = InstalledAppStore::open(&path).unwrap();
    let notes = package("notes", b"<h1>v1</h1>".to_vec());
    store.approve(&notes).unwrap();
    Connection::open(&path)
        .unwrap()
        .execute(
            "UPDATE team_approved_package_assets SET bytes = ?1 WHERE path = 'index.html'",
            params![b"<h1>v2</h1>".to_vec()],
        )
        .unwrap();
    assert!(matches!(
        store.load_approved(notes.manifest().app_id(), &notes.digest()),
        Err(StoreError::InvalidPackage(_))
    ));
}

#[test]
fn spec_plugin_018_a_store_made_with_windows_line_endings_opens_and_upgrades() {
    let unix = |sql: &str| sql.replace("\r\n", "\n");
    for definition in [
        unix(include_str!("../src/infrastructure/installed_store.sql")),
        unix(include_str!("fixtures/installed_store_v4.sql")),
    ] {
        let (_fixture, path) = private_database();
        let _private =
            nessa_local_storage::open(&path, nessa_local_storage::OpenMode::OpenOrCreate).unwrap();
        let connection = Connection::open(&path).unwrap();
        connection
            .execute_batch(&definition.replace('\n', "\r\n"))
            .unwrap();
        drop(connection);
        InstalledAppStore::open(&path).unwrap();
    }
}

#[test]
fn spec_plugin_018_a_version_4_stores_approvals_are_dropped_and_kept_to_record() {
    let (_fixture, path) = private_database();
    let _private =
        nessa_local_storage::open(&path, nessa_local_storage::OpenMode::OpenOrCreate).unwrap();
    let connection = Connection::open(&path).unwrap();
    connection
        .execute_batch(include_str!("fixtures/installed_store_v4.sql"))
        .unwrap();
    connection
        .execute(
            "INSERT INTO team_approved_versions (app_id, digest) VALUES ('notes', ?1)",
            params!["a".repeat(64)],
        )
        .unwrap();
    connection
        .execute(
            "INSERT INTO team_blocked_sources (source) VALUES ('example.com')",
            [],
        )
        .unwrap();
    drop(connection);

    let mut store = InstalledAppStore::open(&path).unwrap();
    let rules = store.team_rules().unwrap();
    assert_eq!(rules.approved().count(), 0);
    assert_eq!(rules.blocked().count(), 1);
    let notes = ExtensionAppId::new("notes").unwrap();
    assert_eq!(
        store.dropped_approvals().unwrap(),
        vec![nessa_app_package::DroppedApproval {
            app: notes,
            digest: "a".repeat(64),
            store_version: 5,
        }]
    );
    let dropped = store.dropped_approvals().unwrap().remove(0);
    store.forget_dropped(&dropped).unwrap();
    assert!(store.dropped_approvals().unwrap().is_empty());
    drop(store);
    let shape = |path: &std::path::Path| -> Vec<(String, String)> {
        let connection = Connection::open(path).unwrap();
        let mut query = connection
            .prepare("SELECT name, coalesce(sql, '') FROM sqlite_schema ORDER BY name")
            .unwrap();
        let rows = query
            .query_map([], |row| Ok((row.get(0)?, row.get::<_, String>(1)?)))
            .unwrap()
            .map(Result::unwrap)
            .map(|(name, sql)| (name, sql.split_whitespace().collect()))
            .collect();
        rows
    };
    let (_new, fresh) = private_database();
    drop(InstalledAppStore::open(&fresh).unwrap());
    assert_eq!(shape(&path), shape(&fresh));
    let reopened = InstalledAppStore::open(&path).unwrap();
    assert!(reopened.dropped_approvals().unwrap().is_empty());
    let version: i64 = Connection::open(&path)
        .unwrap()
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .unwrap();
    assert_eq!(version, 10);
}

fn asked(request_id: &str) -> nessa_app_package::AppsRequester {
    nessa_app_package::AppsRequester {
        organization_id: "org".into(),
        principal_id: "owner".into(),
        credential_id: "desktop".into(),
        audience_id: "gateway".into(),
        request_id: request_id.into(),
    }
}

fn ending(
    app: &ExtensionAppId,
    operation_id: &str,
    request_id: &str,
) -> nessa_app_package::AppEnding {
    nessa_app_package::AppEnding {
        app: app.clone(),
        operation_id: operation_id.into(),
        by: asked(request_id),
        blocked_source: Some(AppSource::new("example.com").unwrap()),
        removed: false,
    }
}

#[test]
fn spec_plugin_006_an_ending_is_kept_until_its_removal_is_recorded() {
    let (_fixture, path) = private_database();
    let mut store = InstalledAppStore::open(&path).unwrap();
    let notes = package("notes", b"<h1>v1</h1>".to_vec());
    let app = notes.manifest().app_id().clone();
    let first = ending(&app, "op-1", "b1");
    assert!(matches!(
        store.begin_ending(&first),
        Err(StoreError::NotInstalled)
    ));
    store.install(&notes).unwrap();
    assert_eq!(store.ending(&app).unwrap(), None);
    store.begin_ending(&first).unwrap();
    let again = ending(&app, "op-2", "b1");
    store.begin_ending(&again).unwrap();
    drop(store);

    let mut store = InstalledAppStore::open(&path).unwrap();
    assert_eq!(store.ending(&app).unwrap(), Some(again.clone()));
    assert!(store.removals_unrecorded().unwrap().is_empty());
    store.forget_ending(&app, "op-2").unwrap();
    assert_eq!(
        store.ending(&app).unwrap(),
        Some(again.clone()),
        "an app still installed stays marked"
    );
    store.remove(&app).unwrap();
    let removed = nessa_app_package::AppEnding {
        removed: true,
        ..again
    };
    assert_eq!(store.removals_unrecorded().unwrap(), vec![removed.clone()]);
    assert_eq!(store.block_ended(&asked("b1")).unwrap(), ["notes"]);
    assert!(store.block_ended(&asked("b2")).unwrap().is_empty());
    store.install(&notes).unwrap();
    assert!(matches!(
        store.begin_ending(&ending(&app, "op-3", "u1")),
        Err(StoreError::NotInstalled)
    ));
    assert_eq!(
        store.removals_unrecorded().unwrap(),
        vec![removed],
        "a removal not yet recorded is never replaced"
    );
    store.forget_ending(&app, "op-1").unwrap();
    assert_eq!(store.removals_unrecorded().unwrap().len(), 1);
    store.forget_ending(&app, "op-2").unwrap();
    assert_eq!(store.ending(&app).unwrap(), None);
}

#[test]
fn spec_plugin_006_a_source_request_is_kept_with_the_rule_it_set() {
    use nessa_apps_core::source_request::{HeldRequest, RequestState, SourceAsk};
    let (_fixture, path) = private_database();
    let mut store = InstalledAppStore::open(&path).unwrap();
    let source = AppSource::new("example.com").unwrap();
    assert_eq!(store.source_request(&asked("b1")).unwrap(), None);
    assert!(!store.set_blocked(&source, true, &asked("b1")).unwrap());
    let held = |blocked, state| {
        Some(HeldRequest {
            ask: SourceAsk {
                source: source.clone(),
                blocked,
            },
            state,
        })
    };
    assert_eq!(
        store.source_request(&asked("b1")).unwrap(),
        held(true, RequestState::Unfinished)
    );
    store.finish_source_request(&asked("b1")).unwrap();
    assert!(store.set_blocked(&source, false, &asked("b2")).unwrap());
    drop(store);

    let mut store = InstalledAppStore::open(&path).unwrap();
    assert_eq!(
        store.source_request(&asked("b1")).unwrap(),
        held(true, RequestState::Finished)
    );
    assert_eq!(
        store.source_request(&asked("b2")).unwrap(),
        held(false, RequestState::Unfinished)
    );
    let other = nessa_app_package::AppsRequester {
        principal_id: "another".into(),
        ..asked("b1")
    };
    assert_eq!(store.source_request(&other).unwrap(), None);

    let elsewhere = AppSource::new("example.org").unwrap();
    store.set_blocked(&elsewhere, false, &asked("e1")).unwrap();
    store.set_blocked(&source, false, &asked("b3")).unwrap();
    assert_eq!(
        store.source_request(&asked("b2")).unwrap(),
        held(false, RequestState::Unfinished),
        "the same rule again replaces nothing"
    );
    store.set_blocked(&source, true, &asked("b4")).unwrap();
    store.set_blocked(&source, false, &asked("b5")).unwrap();
    for (request, state) in [
        ("b2", RequestState::Replaced),
        ("b3", RequestState::Replaced),
        ("b5", RequestState::Unfinished),
    ] {
        assert_eq!(
            store.source_request(&asked(request)).unwrap(),
            held(false, state),
            "{request}"
        );
    }
    assert_eq!(
        store.source_request(&asked("b1")).unwrap(),
        held(true, RequestState::Finished)
    );
    assert_eq!(
        store.source_request(&asked("e1")).unwrap().unwrap().state,
        RequestState::Unfinished,
        "another source's request is untouched"
    );
}

#[test]
fn spec_plugin_006_a_refused_block_keeps_no_request() {
    let (_fixture, path) = private_database();
    let mut store = InstalledAppStore::open(&path).unwrap();
    for index in 0..nessa_app_package::MAX_BLOCKED_SOURCES {
        store
            .set_blocked(
                &AppSource::new(format!("a{index}.com")).unwrap(),
                true,
                &asked(&format!("b{index}")),
            )
            .unwrap();
    }
    assert!(matches!(
        store.set_blocked(&AppSource::new("past.com").unwrap(), true, &asked("past")),
        Err(StoreError::TeamRulesFull)
    ));
    assert_eq!(store.source_request(&asked("past")).unwrap(), None);
}

#[test]
fn spec_plugin_006_a_version_5_stores_approvals_without_a_source_are_dropped() {
    let (_fixture, path) = private_database();
    let _private =
        nessa_local_storage::open(&path, nessa_local_storage::OpenMode::OpenOrCreate).unwrap();
    let local = package("notes", b"<h1>local</h1>".to_vec());
    let sourced = with_source(&package("calendar", b"<h1>team</h1>".to_vec()));
    let connection = Connection::open(&path).unwrap();
    connection
        .execute_batch(include_str!("fixtures/installed_store_v5.sql"))
        .unwrap();
    for each in [&local, &sourced] {
        let app = each.manifest().app_id().as_str();
        connection
            .execute(
                "INSERT INTO team_approved_packages (app_id, digest, manifest) VALUES (?1, ?2, ?3)",
                params![app, each.digest(), each.manifest().json()],
            )
            .unwrap();
        for (name, bytes) in each.assets() {
            connection
                .execute(
                    "INSERT INTO team_approved_package_assets (app_id, digest, path, bytes)
                     VALUES (?1, ?2, ?3, ?4)",
                    params![app, each.digest(), name, bytes],
                )
                .unwrap();
        }
    }
    drop(connection);

    let mut store = InstalledAppStore::open(&path).unwrap();
    assert_eq!(
        store.dropped_approvals().unwrap(),
        vec![nessa_app_package::DroppedApproval {
            app: local.manifest().app_id().clone(),
            digest: local.digest(),
            store_version: 6,
        }]
    );
    let rules = store.team_rules().unwrap();
    assert_eq!(
        rules.approved().collect::<Vec<_>>(),
        vec![(sourced.manifest().app_id(), sourced.digest().as_str())]
    );
    assert_eq!(approved_assets(&path), 2);
    assert!(store
        .load_approved(sourced.manifest().app_id(), &sourced.digest())
        .unwrap()
        .is_some());
}

#[test]
fn spec_plugin_005_a_version_5_stores_team_installs_without_a_source_become_local() {
    use nessa_apps_core::update::VersionTrust;
    let (_fixture, path) = private_database();
    let _private =
        nessa_local_storage::open(&path, nessa_local_storage::OpenMode::OpenOrCreate).unwrap();
    let connection = Connection::open(&path).unwrap();
    connection
        .execute_batch(include_str!("fixtures/installed_store_v5.sql"))
        .unwrap();
    let unsourced = |app: &str| {
        let package = package(app, b"<h1>app</h1>".to_vec());
        serde_json::from_slice::<serde_json::Value>(package.manifest().json()).unwrap()
    };
    let named_null = {
        let mut manifest = unsourced("null");
        manifest["source"] = serde_json::Value::Null;
        manifest
    };
    let sourced = {
        let mut manifest = unsourced("sourced");
        manifest["source"] = json!("apps.example.com");
        manifest
    };
    for (app, trust, manifest) in [
        ("missing", "team", unsourced("missing").to_string()),
        ("null", "team", named_null.to_string()),
        ("sourced", "team", sourced.to_string()),
        ("shipped", "nessa", unsourced("shipped").to_string()),
        ("own", "local", unsourced("own").to_string()),
        ("damaged", "team", "{".to_owned()),
    ] {
        connection
            .execute(
                "INSERT INTO installed_apps (app_id, manifest) VALUES (?1, ?2)",
                params![app, manifest.as_bytes()],
            )
            .unwrap();
        connection
            .execute(
                "INSERT INTO installed_app_setup (app_id, install_id, step, generation, trust)
                 VALUES (?1, ?1, 3, 0, ?2)",
                params![app, trust],
            )
            .unwrap();
    }
    drop(connection);

    let mut store = InstalledAppStore::open(&path).unwrap();
    for (app, trust) in [
        ("missing", VersionTrust::Local),
        ("null", VersionTrust::Local),
        ("sourced", VersionTrust::ApprovedByTeam),
        ("shipped", VersionTrust::MadeByNessa),
        ("own", VersionTrust::Local),
        ("damaged", VersionTrust::Local),
    ] {
        let app = ExtensionAppId::new(app).unwrap();
        assert_eq!(store.setup(&app).unwrap().unwrap().trust, trust, "{app:?}");
    }
    let owed = |app: &str, package_version: Option<&str>| nessa_app_package::LoweredTrust {
        app: ExtensionAppId::new(app).unwrap(),
        install_id: app.into(),
        package_version: package_version.map(str::to_owned),
        before: VersionTrust::ApprovedByTeam,
        store_version: 6,
    };
    let all = [
        owed("damaged", None),
        owed("missing", Some("1.0.0")),
        owed("null", Some("1.0.0")),
    ];
    assert_eq!(store.lowered_trust().unwrap(), all);
    store
        .remove(&ExtensionAppId::new("missing").unwrap())
        .unwrap();
    drop(store);
    let mut store = InstalledAppStore::open(&path).unwrap();
    assert_eq!(
        store.lowered_trust().unwrap(),
        all,
        "a removal and a later start keep what is owed"
    );
    store.forget_lowered(&all[1]).unwrap();
    assert_eq!(
        store.lowered_trust().unwrap(),
        [all[0].clone(), all[2].clone()]
    );
}

#[test]
fn spec_apppane_001_a_version_6_stores_places_become_views() {
    use nessa_app_package::ViewPlace;
    use nessa_apps_core::update::VersionTrust;
    let (_fixture, path) = private_database();
    let _private =
        nessa_local_storage::open(&path, nessa_local_storage::OpenMode::OpenOrCreate).unwrap();
    let connection = Connection::open(&path).unwrap();
    connection
        .execute_batch(include_str!("fixtures/installed_store_v6.sql"))
        .unwrap();
    let placed = |app: &str, place: serde_json::Value| {
        let package = package(app, b"<h1>app</h1>".to_vec());
        let mut manifest =
            serde_json::from_slice::<serde_json::Value>(package.manifest().json()).unwrap();
        manifest["place"] = place;
        (manifest.to_string(), package)
    };
    let plain = package("plain", b"<h1>app</h1>".to_vec());
    let untouched = String::from_utf8(plain.manifest().json().to_vec()).unwrap();
    let (sidebar, contents) = placed("pinned", json!("sidebar"));
    let (nowhere, _) = placed("nowhere", serde_json::Value::Null);
    let (full, _) = placed("full", json!("sidebar"));
    let mut full = serde_json::from_str::<serde_json::Value>(&full).unwrap();
    let room = nessa_app_package::MAX_MANIFEST_BYTES - full.to_string().len();
    full["packageVersion"] = json!(format!("1.0.0{}", "0".repeat(room)));
    let full = full.to_string();
    assert_eq!(full.len(), nessa_app_package::MAX_MANIFEST_BYTES);
    let script = b"export {}".to_vec();
    let (program, _) = placed("program", json!("sidebar"));
    let mut program = serde_json::from_str::<serde_json::Value>(&program).unwrap();
    program["server"] = json!({"entry": "main.mjs", "runtime": "node"});
    program["assets"].as_array_mut().unwrap().push(json!({
        "path": "main.mjs",
        "sizeBytes": script.len(),
        "sha256": hex::encode(Sha256::digest(&script)),
    }));
    let program = program.to_string();
    for (app, trust, manifest) in [
        ("pinned", "team", &sidebar),
        ("nowhere", "local", &nowhere),
        ("plain", "team", &untouched),
        ("program", "local", &program),
        ("full", "local", &full),
    ] {
        connection
            .execute(
                "INSERT INTO installed_apps (app_id, manifest) VALUES (?1, ?2)",
                params![app, manifest.as_bytes()],
            )
            .unwrap();
        connection
            .execute(
                "INSERT INTO installed_app_setup (app_id, install_id, step, generation, trust)
                 VALUES (?1, ?1, 3, 0, ?2)",
                params![app, trust],
            )
            .unwrap();
        for (name, bytes) in contents.assets() {
            connection
                .execute(
                    "INSERT INTO installed_app_assets (app_id, path, bytes) VALUES (?1, ?2, ?3)",
                    params![app, name, bytes],
                )
                .unwrap();
        }
    }
    connection
        .execute(
            "INSERT INTO installed_app_assets (app_id, path, bytes)
             VALUES ('program', 'main.mjs', ?1)",
            params![script],
        )
        .unwrap();
    connection
        .execute(
            "INSERT INTO installed_app_mounts (app_id, sidebar) VALUES ('pinned', 1)",
            [],
        )
        .unwrap();
    for (app, digest, manifest) in [
        ("pinned", "a".repeat(64), &sidebar),
        ("plain", plain.digest(), &untouched),
    ] {
        connection
            .execute(
                "INSERT INTO team_approved_packages (app_id, digest, manifest) VALUES (?1, ?2, ?3)",
                params![app, digest, manifest.as_bytes()],
            )
            .unwrap();
        for (name, bytes) in contents.assets() {
            connection
                .execute(
                    "INSERT INTO team_approved_package_assets (app_id, digest, path, bytes)
                     VALUES (?1, ?2, ?3, ?4)",
                    params![app, digest, name, bytes],
                )
                .unwrap();
        }
    }
    drop(connection);

    let mut store = InstalledAppStore::open(&path).unwrap();
    let app = |id: &str| ExtensionAppId::new(id).unwrap();
    let listed = store.inventory().unwrap();
    let ids: Vec<_> = listed.iter().map(|each| each.app_id().as_str()).collect();
    assert_eq!(ids, ["full", "nowhere", "pinned", "plain", "program"]);
    assert!(listed[4].views().is_empty());
    let pinned = &listed[2];
    assert!(pinned.mounted_sidebar());
    assert_eq!(pinned.views().len(), 1);
    assert_eq!(pinned.views()[0].title(), Some("pinned"));
    assert_eq!(
        pinned.views()[0].places(),
        [ViewPlace::Sidebar, ViewPlace::Pane]
    );
    assert_eq!(listed[1].views()[0].places(), [ViewPlace::Pane]);
    assert_eq!(listed[0].views()[0].places(), [ViewPlace::Pane]);
    assert!(store.load(&app("full")).unwrap().is_some());
    assert_eq!(listed[3].digest(), plain.digest());
    assert!(store.load(&app("pinned")).unwrap().is_some());

    assert_eq!(
        store.dropped_approvals().unwrap(),
        vec![nessa_app_package::DroppedApproval {
            app: app("pinned"),
            digest: "a".repeat(64),
            store_version: 7,
        }]
    );
    assert_eq!(store.team_rules().unwrap().approved().count(), 1);
    assert_eq!(
        store.lowered_trust().unwrap(),
        vec![nessa_app_package::LoweredTrust {
            app: app("pinned"),
            install_id: "pinned".into(),
            package_version: Some("1.0.0".into()),
            before: VersionTrust::ApprovedByTeam,
            store_version: 7,
        }]
    );
    let trust =
        |store: &mut InstalledAppStore, id: &str| store.setup(&app(id)).unwrap().unwrap().trust;
    assert_eq!(trust(&mut store, "pinned"), VersionTrust::Local);
    assert_eq!(trust(&mut store, "plain"), VersionTrust::ApprovedByTeam);
    store.remove(&app("pinned")).unwrap();
}

#[test]
fn spec_appright_006_a_version_8_stores_permissions_become_rights() {
    use nessa_apps_core::update::VersionTrust;
    use nessa_types::app_rights::PluginRight;
    let (_fixture, path) = private_database();
    let _private =
        nessa_local_storage::open(&path, nessa_local_storage::OpenMode::OpenOrCreate).unwrap();
    let connection = Connection::open(&path).unwrap();
    connection
        .execute_batch(include_str!("fixtures/installed_store_v8.sql"))
        .unwrap();
    let script = b"export {}".to_vec();
    let asking = |app: &str, asks: serde_json::Value, server: bool, version: Option<String>| {
        let package = package(app, b"<h1>app</h1>".to_vec());
        let mut manifest =
            serde_json::from_slice::<serde_json::Value>(package.manifest().json()).unwrap();
        manifest["requestedCapabilities"] = asks;
        if server {
            manifest["server"] = json!({"entry": "main.mjs", "runtime": "node"});
            manifest["assets"].as_array_mut().unwrap().push(json!({
                "path": "main.mjs",
                "sizeBytes": script.len(),
                "sha256": hex::encode(Sha256::digest(&script)),
            }));
        }
        if let Some(version) = version {
            manifest["packageVersion"] = json!(version);
        }
        (manifest.to_string(), package)
    };
    let every = json!([
        "list",
        "read",
        "create",
        "subscribe",
        "stop",
        "send",
        "issues",
        "allIssues",
        "artifacts",
        "tabs",
        "readOthers",
        "allChats",
        "github",
        "records"
    ]);
    let (whole, contents) = asking("whole", every.clone(), false, None);
    let room = nessa_app_package::MAX_MANIFEST_BYTES
        - asking("full", every.clone(), false, Some(String::new()))
            .0
            .len();
    let (full, _) = asking("full", every, false, Some("1".repeat(room)));
    assert_eq!(full.len(), nessa_app_package::MAX_MANIFEST_BYTES);
    let (silent, _) = asking("silent", json!([]), false, None);
    let (chatty, _) = asking("chatty", json!(["create", "send", "list"]), false, None);
    let (signed, _) = asking("signed", json!(["github"]), true, None);
    let narrow = [
        (
            "muted",
            json!(["list", "read", "create", "send"]),
            r#"["read","list"]"#,
        ),
        ("roaming", json!(["allIssues"]), "[]"),
        ("quiet", json!(["issues", "allIssues"]), r#"["issues"]"#),
        ("helper", json!(["issues", "artifacts", "tabs"]), "[]"),
        ("opener", json!(["tabs"]), r#"["tabs"]"#),
        (
            "barred",
            json!(["create", "send", "issues", "tabs"]),
            r#"["tabs"]"#,
        ),
        (
            "allowed",
            json!(["read", "create", "readOthers", "allChats", "tabs"]),
            r#"["read","readOthers","tabs"]"#,
        ),
        (
            "refused",
            json!(["read", "create", "allChats"]),
            r#"["create","allChats"]"#,
        ),
    ]
    .map(|(app, asks, off)| (app, asking(app, asks, false, None).0, off));
    for (app, trust, off, manifest) in [
        ("whole", "team", "[]", &whole),
        ("full", "nessa", "[]", &full),
        ("silent", "team", "[]", &silent),
        ("chatty", "local", r#"["send"]"#, &chatty),
        ("signed", "local", "[]", &signed),
    ]
    .into_iter()
    .chain(
        narrow
            .iter()
            .map(|(app, asks, off)| (*app, "local", *off, asks)),
    ) {
        connection
            .execute(
                "INSERT INTO installed_apps (app_id, manifest) VALUES (?1, ?2)",
                params![app, manifest.as_bytes()],
            )
            .unwrap();
        connection
            .execute(
                "INSERT INTO installed_app_setup
                 (app_id, install_id, step, generation, trust, turned_off, chosen_off)
                 VALUES (?1, ?1, 3, 0, ?2, ?3, ?3)",
                params![app, trust, off],
            )
            .unwrap();
        for (name, bytes) in contents.assets() {
            connection
                .execute(
                    "INSERT INTO installed_app_assets (app_id, path, bytes) VALUES (?1, ?2, ?3)",
                    params![app, name, bytes],
                )
                .unwrap();
        }
    }
    connection
        .execute(
            "INSERT INTO installed_app_assets (app_id, path, bytes)
             VALUES ('signed', 'main.mjs', ?1)",
            params![script],
        )
        .unwrap();
    for (app, digest, manifest) in [
        ("whole", "a".repeat(64), &whole),
        ("silent", hex::encode(Sha256::digest(&silent)), &silent),
    ] {
        connection
            .execute(
                "INSERT INTO team_approved_packages (app_id, digest, manifest) VALUES (?1, ?2, ?3)",
                params![app, digest, manifest.as_bytes()],
            )
            .unwrap();
        for (name, bytes) in contents.assets() {
            connection
                .execute(
                    "INSERT INTO team_approved_package_assets (app_id, digest, path, bytes)
                     VALUES (?1, ?2, ?3, ?4)",
                    params![app, digest, name, bytes],
                )
                .unwrap();
        }
    }
    drop(connection);

    let mut store = InstalledAppStore::open(&path).unwrap();
    let app = |id: &str| ExtensionAppId::new(id).unwrap();
    assert_eq!(store.inventory().unwrap().len(), 13);
    for (id, asks) in [
        (
            "whole",
            &[
                PluginRight::SessionsRead,
                PluginRight::SessionsChange,
                PluginRight::SessionsReadEverywhere,
                PluginRight::SessionsChangeEverywhere,
                PluginRight::IssuesChange,
                PluginRight::IssuesChangeEverywhere,
                PluginRight::ArtifactsChange,
                PluginRight::RecordsChange,
                PluginRight::WindowChange,
            ][..],
        ),
        ("full", &[][..]),
        ("silent", &[][..]),
        (
            "chatty",
            &[PluginRight::SessionsRead, PluginRight::SessionsChange][..],
        ),
        ("signed", &[PluginRight::RecordsRead][..]),
        (
            "muted",
            &[PluginRight::SessionsRead, PluginRight::SessionsChange][..],
        ),
        ("roaming", &[][..]),
        (
            "quiet",
            &[
                PluginRight::IssuesChange,
                PluginRight::IssuesChangeEverywhere,
            ][..],
        ),
        (
            "helper",
            &[
                PluginRight::IssuesChange,
                PluginRight::ArtifactsChange,
                PluginRight::WindowChange,
            ][..],
        ),
        ("opener", &[PluginRight::WindowChange][..]),
    ] {
        let package = store.load(&app(id)).unwrap().unwrap();
        let held: Vec<_> = package
            .manifest()
            .requested_capabilities()
            .iter()
            .copied()
            .collect();
        assert_eq!(held, asks, "{id}");
    }
    let setup = |store: &mut InstalledAppStore, id: &str| store.setup(&app(id)).unwrap().unwrap();
    for (id, off) in [
        ("whole", &[][..]),
        ("chatty", &["sessions.change"][..]),
        ("signed", &["records.read"][..]),
        ("muted", &["sessions.read"][..]),
        ("roaming", &[][..]),
        ("quiet", &["issues.change"][..]),
        ("helper", &[][..]),
        ("barred", &["sessions.change", "window.change"][..]),
        ("allowed", &["window.change"][..]),
        (
            "refused",
            &["sessions.change", "sessions.change.everywhere"][..],
        ),
        ("opener", &["window.change"][..]),
    ] {
        assert_eq!(setup(&mut store, id).turned_off, off, "{id}");
    }
    let renamed = store.renamed_permissions().unwrap();
    assert_eq!(
        renamed
            .iter()
            .map(|each| each.app.as_str())
            .collect::<Vec<_>>(),
        [
            "allowed", "barred", "chatty", "full", "helper", "muted", "opener", "quiet", "refused",
            "roaming", "signed", "whole"
        ]
    );
    assert_eq!(
        renamed[5],
        nessa_app_package::RenamedPermissions {
            app: app("muted"),
            install_id: "muted".into(),
            requested: (
                ["list", "read", "create", "send"].map(Into::into).into(),
                ["sessions.change", "sessions.read"].map(Into::into).into(),
            ),
            turned_off: (
                ["read", "list"].map(Into::into).into(),
                ["sessions.read"].map(Into::into).into(),
            ),
            store_version: 9,
        }
    );
    for each in &renamed {
        store.forget_renamed(each).unwrap();
    }
    assert_eq!(store.renamed_permissions().unwrap(), []);
    assert_eq!(setup(&mut store, "whole").trust, VersionTrust::Local);
    assert_eq!(
        setup(&mut store, "silent").trust,
        VersionTrust::ApprovedByTeam
    );
    assert_eq!(
        store.dropped_approvals().unwrap(),
        vec![nessa_app_package::DroppedApproval {
            app: app("whole"),
            digest: "a".repeat(64),
            store_version: 9,
        }]
    );
    assert_eq!(store.team_rules().unwrap().approved().count(), 1);
}

#[test]
fn spec_appright_006_a_version_9_stores_rights_take_their_new_names() {
    use nessa_apps_core::update::VersionTrust;
    use nessa_types::app_rights::PluginRight;
    let (_fixture, path) = private_database();
    drop(InstalledAppStore::open(&path).unwrap());
    let held = package("notes", b"<h1>app</h1>".to_vec());
    let mut manifest = serde_json::from_slice::<serde_json::Value>(held.manifest().json()).unwrap();
    manifest["requestedCapabilities"] =
        json!(["chats.read", "devices.read.everywhere", "issues.change"]);
    manifest["views"] = json!([{"id": "aside", "title": "Aside", "places": ["pane"]}]);
    manifest["commands"] = json!([
        {"id": "first", "title": "First", "on": ["chat"], "view": "aside"},
        {"id": "second", "title": "Second", "on": ["chat"], "view": "aside"},
    ]);
    let connection = Connection::open(&path).unwrap();
    connection
        .execute(
            "INSERT INTO installed_apps (app_id, manifest) VALUES ('notes', ?1)",
            params![manifest.to_string().as_bytes()],
        )
        .unwrap();
    connection
        .execute_batch(
            r#"INSERT INTO installed_app_setup
                 (app_id, install_id, step, generation, trust, turned_off, chosen_off)
                 VALUES ('notes', 'notes', 3, 0, 'team', '["chats.read"]', '["chats.read"]');
               PRAGMA user_version = 9;"#,
        )
        .unwrap();
    for (name, bytes) in held.assets() {
        connection
            .execute(
                "INSERT INTO installed_app_assets (app_id, path, bytes) VALUES ('notes', ?1, ?2)",
                params![name, bytes],
            )
            .unwrap();
    }
    drop(connection);

    let mut store = InstalledAppStore::open(&path).unwrap();
    let app = ExtensionAppId::new("notes").unwrap();
    let loaded = store.load(&app).unwrap().unwrap();
    let asks: Vec<_> = loaded
        .manifest()
        .requested_capabilities()
        .iter()
        .copied()
        .collect();
    assert_eq!(
        asks,
        [
            PluginRight::SessionsRead,
            PluginRight::IssuesChange,
            PluginRight::MachinesReadEverywhere,
        ]
    );
    assert_eq!(
        loaded
            .manifest()
            .commands()
            .iter()
            .map(|command| (command.id(), command.title()))
            .collect::<Vec<_>>(),
        [("first", "First"), ("second", "Second")]
    );
    let setup = store.setup(&app).unwrap().unwrap();
    assert_eq!(setup.turned_off, ["sessions.read"]);
    assert_eq!(setup.trust, VersionTrust::Local);
    let renamed = store.renamed_permissions().unwrap();
    assert_eq!(renamed.len(), 1);
    assert_eq!(renamed[0].store_version, 10);
    assert_eq!(renamed[0].turned_off.1, ["sessions.read"]);
}
