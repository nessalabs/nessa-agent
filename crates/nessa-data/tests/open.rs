use nessa_data::local::{open, open_current, open_existing, OpenError, Schema, Upgrade};
use std::path::PathBuf;

const DEFINITION: &str = "CREATE TABLE parents (id TEXT PRIMARY KEY) STRICT;
CREATE TABLE children (parent TEXT NOT NULL REFERENCES parents(id), note TEXT) STRICT;
PRAGMA user_version = 3;
";

fn schema() -> Schema {
    Schema::new(DEFINITION).unwrap()
}

fn private_directory() -> (tempfile::TempDir, PathBuf) {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path().join("private");
    nessa_local_storage::create_directory(&root).unwrap();
    (directory, root)
}

#[test]
fn open_existing_leaves_a_missing_file_absent_and_opens_one_that_is_there() {
    let (_directory, root) = private_directory();
    let path = root.join("store.sqlite3");
    assert!(matches!(
        open_existing(&path, &schema()),
        Err(OpenError::File(error)) if error.kind() == std::io::ErrorKind::NotFound
    ));
    assert!(!path.exists());
    drop(open(&path, &schema()).unwrap());
    drop(open_existing(&path, &schema()).unwrap());
    assert!(path.is_file());
}

#[test]
fn current_only_open_does_not_create_initialize_or_change_the_journal() {
    let (_directory, root) = private_directory();
    let path = root.join("store.sqlite3");
    assert!(
        matches!(open_current(&path, &schema()), Err(OpenError::File(error))
        if error.kind() == std::io::ErrorKind::NotFound)
    );
    assert!(!path.exists());

    drop(nessa_local_storage::open(&path, nessa_local_storage::OpenMode::CreateNew).unwrap());
    assert!(matches!(
        open_current(&path, &schema()),
        Err(OpenError::Version {
            found: 0,
            expected: 3,
        })
    ));
    assert!(std::fs::read(&path).unwrap().is_empty());

    let connection = open(&path, &schema()).unwrap();
    let _: String = connection
        .pragma_update_and_check(None, "journal_mode", "WAL", |row| row.get(0))
        .unwrap();
    connection
        .execute("INSERT INTO parents (id) VALUES ('kept')", [])
        .unwrap();
    drop(connection);
    let reopened = open_current(&path, &schema()).unwrap();
    let journal: String = reopened
        .pragma_query_value(None, "journal_mode", |row| row.get(0))
        .unwrap();
    let id: String = reopened
        .query_row("SELECT id FROM parents", [], |row| row.get(0))
        .unwrap();
    assert_eq!(journal, "wal");
    assert_eq!(id, "kept");
}

#[test]
fn an_empty_file_is_given_the_schema_at_its_version_and_reopened_as_it_is() {
    let (_directory, root) = private_directory();
    let path = root.join("store.sqlite3");
    let connection = open(&path, &schema()).unwrap();
    let version: u32 = connection
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .unwrap();
    assert_eq!(version, 3);
    connection
        .execute("INSERT INTO parents (id) VALUES ('kept')", [])
        .unwrap();
    drop(connection);
    let reopened = open(&path, &schema()).unwrap();
    let kept: String = reopened
        .query_row("SELECT id FROM parents", [], |row| row.get(0))
        .unwrap();
    assert_eq!(kept, "kept");
}

#[test]
fn another_version_is_refused_and_left_as_it_was() {
    let (_directory, root) = private_directory();
    let path = root.join("store.sqlite3");
    drop(open(&path, &schema()).unwrap());
    let later =
        Schema::new("CREATE TABLE other (id TEXT) STRICT;\nPRAGMA user_version = 4;").unwrap();
    assert!(matches!(
        open(&path, &later),
        Err(OpenError::Version {
            found: 3,
            expected: 4
        })
    ));
    // Untouched: the version it had, and none of the refused schema — nor a
    // write-ahead journal mode it was left in.
    let other = rusqlite_connection(&path);
    let _: String = other
        .pragma_update_and_check(None, "journal_mode", "WAL", |row| row.get(0))
        .unwrap();
    drop(other);
    assert!(matches!(
        open(&path, &later),
        Err(OpenError::Version { .. })
    ));
    let journal: String = rusqlite_connection(&path)
        .pragma_query_value(None, "journal_mode", |row| row.get(0))
        .unwrap();
    assert_eq!(journal, "wal");
    let connection = open(&path, &schema()).unwrap();
    let other: u32 = connection
        .query_row(
            "SELECT count(*) FROM sqlite_schema WHERE name = 'other'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(other, 0);
}

#[test]
fn a_negative_version_is_another_version() {
    let (_directory, root) = private_directory();
    let path = root.join("store.sqlite3");
    drop(open(&path, &schema()).unwrap());
    rusqlite_connection(&path)
        .pragma_update(None, "user_version", -1)
        .unwrap();
    assert!(matches!(
        open(&path, &schema()),
        Err(OpenError::Version {
            found: -1,
            expected: 3
        })
    ));
}

#[test]
fn tables_without_a_version_are_refused_rather_than_given_a_schema() {
    let (_directory, root) = private_directory();
    let path = root.join("store.sqlite3");
    drop(nessa_local_storage::open(&path, nessa_local_storage::OpenMode::CreateNew).unwrap());
    rusqlite_connection(&path)
        .execute_batch("CREATE TABLE stray (id TEXT);")
        .unwrap();
    assert!(matches!(
        open(&path, &schema()),
        Err(OpenError::Version {
            found: 0,
            expected: 3
        })
    ));
}

#[test]
fn a_schema_states_its_version_once_in_its_definition() {
    assert_eq!(schema().version(), 3);
    for definition in [
        "CREATE TABLE t (id TEXT) STRICT;",
        "CREATE TABLE t (id TEXT) STRICT;\nPRAGMA user_version = 0;",
        "CREATE TABLE t (id TEXT) STRICT;\nPRAGMA user_version = three;",
        "PRAGMA user_version = 1;\nPRAGMA user_version = 2;",
        "CREATE TABLE t (id TEXT) STRICT;\nPRAGMA user_version = +1;",
        // Only ASCII spacing around the line.
        "CREATE TABLE t (id TEXT) STRICT;\n\u{85}PRAGMA user_version = 1;",
        "CREATE TABLE t (id TEXT) STRICT;\n\u{feff}PRAGMA user_version = 1;",
    ] {
        assert!(
            matches!(Schema::new(definition), Err(OpenError::UnversionedSchema)),
            "{definition}"
        );
    }
}

#[test]
fn a_definition_that_does_not_set_the_version_it_states_is_refused_and_not_kept() {
    let (_directory, root) = private_directory();
    let path = root.join("store.sqlite3");
    // Stated on a line of its own, but inside a comment SQLite never runs.
    let commented =
        Schema::new("CREATE TABLE t (id TEXT) STRICT;\n/*\nPRAGMA user_version = 5;\n*/").unwrap();
    assert!(matches!(
        open(&path, &commented),
        Err(OpenError::Version {
            found: 0,
            expected: 5
        })
    ));
    // Nothing of it was kept: the file is still empty and takes a schema.
    assert_eq!(
        open(&path, &schema())
            .unwrap()
            .pragma_query_value(None, "user_version", |row| row.get::<_, u32>(0))
            .unwrap(),
        3
    );
}

#[test]
fn every_connection_enforces_keys_and_overwrites_what_it_deletes() {
    let (_directory, root) = private_directory();
    let path = root.join("store.sqlite3");
    drop(open(&path, &schema()).unwrap());
    let connection = open(&path, &schema()).unwrap();
    assert!(connection
        .execute(
            "INSERT INTO children (parent, note) VALUES ('nobody', 'x')",
            []
        )
        .is_err());
    let secure_delete: i64 = connection
        .pragma_query_value(None, "secure_delete", |row| row.get(0))
        .unwrap();
    assert_eq!(secure_delete, 1);
    let journal: String = connection
        .pragma_query_value(None, "journal_mode", |row| row.get(0))
        .unwrap();
    assert_eq!(journal, "delete");
    let synchronous: i64 = connection
        .pragma_query_value(None, "synchronous", |row| row.get(0))
        .unwrap();
    assert_eq!(synchronous, 3);
    let fullfsync: i64 = connection
        .pragma_query_value(None, "fullfsync", |row| row.get(0))
        .unwrap();
    assert_eq!(fullfsync, 1);
    // What was deleted is not left readable in the file.
    let marker = "a-summary-somebody-deleted";
    connection
        .execute("INSERT INTO parents (id) VALUES (?1)", [marker])
        .unwrap();
    connection
        .execute("DELETE FROM parents WHERE id = ?1", [marker])
        .unwrap();
    drop(connection);
    let bytes = std::fs::read(&path).unwrap();
    assert!(!bytes
        .windows(marker.len())
        .any(|window| window == marker.as_bytes()));
}

#[test]
fn a_file_that_is_not_a_database_is_refused_and_left_as_it_was() {
    let (_directory, root) = private_directory();
    let path = root.join("store.sqlite3");
    let mut file =
        nessa_local_storage::open(&path, nessa_local_storage::OpenMode::CreateNew).unwrap();
    std::io::Write::write_all(&mut file, &[7; 4096]).unwrap();
    drop(file);
    assert!(matches!(
        open(&path, &schema()),
        Err(OpenError::Unreadable(_))
    ));
    assert_eq!(std::fs::read(&path).unwrap(), [7; 4096]);
}

#[test]
fn a_file_left_in_write_ahead_mode_is_opened_in_the_rollback_journal() {
    let (_directory, root) = private_directory();
    let path = root.join("store.sqlite3");
    drop(open(&path, &schema()).unwrap());
    let other = rusqlite_connection(&path);
    let _: String = other
        .pragma_update_and_check(None, "journal_mode", "WAL", |row| row.get(0))
        .unwrap();
    drop(other);
    let connection = open(&path, &schema()).unwrap();
    let journal: String = connection
        .pragma_query_value(None, "journal_mode", |row| row.get(0))
        .unwrap();
    assert_eq!(journal, "delete");
}

#[cfg(unix)]
#[test]
fn the_file_is_created_private_before_sqlite_opens_it() {
    use std::os::unix::fs::PermissionsExt;
    let (_directory, root) = private_directory();
    let path = root.join("store.sqlite3");
    drop(open(&path, &schema()).unwrap());
    let mode = std::fs::metadata(&path).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode, 0o600);
    // Never through a link, and never in a directory others can reach.
    let linked = root.join("linked.sqlite3");
    std::os::unix::fs::symlink(&path, &linked).unwrap();
    assert!(matches!(open(&linked, &schema()), Err(OpenError::File(_))));
    let shared = _directory.path().join("shared");
    std::fs::create_dir(&shared).unwrap();
    std::fs::set_permissions(&shared, std::fs::Permissions::from_mode(0o755)).unwrap();
    assert!(matches!(
        open(&shared.join("store.sqlite3"), &schema()),
        Err(OpenError::Directory(_))
    ));
}

fn rusqlite_connection(path: &std::path::Path) -> nessa_data::local::rusqlite::Connection {
    nessa_data::local::rusqlite::Connection::open(path).unwrap()
}

#[test]
fn a_current_file_with_a_damaged_page_is_refused_and_left_as_it_was() {
    let (_directory, root) = private_directory();
    let path = root.join("store.sqlite3");
    let mut connection = open(&path, &schema()).unwrap();
    // Enough rows to give the table pages of its own beyond its root.
    let rows = connection.transaction().unwrap();
    for n in 0..200 {
        rows.execute(
            "INSERT INTO parents (id) VALUES (?1)",
            [format!("{n:0>200}")],
        )
        .unwrap();
    }
    rows.commit().unwrap();
    let (page_size, root_page): (u32, u32) = connection
        .query_row(
            "SELECT (SELECT page_size FROM pragma_page_size),
                    (SELECT rootpage FROM sqlite_schema WHERE name = 'parents')",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .unwrap();
    drop(connection);
    // The header and the schema page stay whole; the table's root does not.
    let mut bytes = std::fs::read(&path).unwrap();
    let start = ((root_page - 1) * page_size) as usize;
    bytes[start..start + page_size as usize].fill(0xA5);
    std::fs::write(&path, &bytes).unwrap();
    let refused = open(&path, &schema());
    assert!(
        matches!(
            refused,
            Err(OpenError::Damaged(_) | OpenError::Unreadable(_))
        ),
        "{refused:?}"
    );
    assert_eq!(std::fs::read(&path).unwrap(), bytes);
}

const UPGRADED: &str = "CREATE TABLE parents (id TEXT PRIMARY KEY) STRICT;
CREATE TABLE children (parent TEXT NOT NULL REFERENCES parents(id), note TEXT) STRICT;
CREATE TABLE added (id TEXT) STRICT;
CREATE TABLE later (id TEXT) STRICT;
PRAGMA user_version = 5;
";
static STEPS: [Upgrade; 2] = [
    Upgrade::new(
        3,
        "CREATE TABLE added (id TEXT) STRICT;\nPRAGMA user_version = 4;",
    ),
    Upgrade::new(
        4,
        "CREATE TABLE later (id TEXT) STRICT;\nPRAGMA user_version = 5;",
    ),
];

fn upgraded() -> Schema {
    Schema::new(UPGRADED)
        .unwrap()
        .with_upgrades(&STEPS)
        .unwrap()
}

fn tables(path: &std::path::Path) -> Vec<String> {
    let connection = rusqlite_connection(path);
    let mut statement = connection
        .prepare("SELECT name FROM sqlite_schema WHERE type = 'table' ORDER BY name")
        .unwrap();
    let names = statement
        .query_map([], |row| row.get(0))
        .unwrap()
        .collect::<Result<Vec<String>, _>>()
        .unwrap();
    names
}

#[test]
fn an_older_file_is_upgraded_in_one_transaction_and_keeps_its_rows() {
    let (_directory, root) = private_directory();
    let path = root.join("store.sqlite3");
    let connection = open(&path, &schema()).unwrap();
    connection
        .execute("INSERT INTO parents (id) VALUES ('kept')", [])
        .unwrap();
    drop(connection);

    let connection = open(&path, &upgraded()).unwrap();
    let version: u32 = connection
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .unwrap();
    assert_eq!(version, 5);
    let kept: String = connection
        .query_row("SELECT id FROM parents", [], |row| row.get(0))
        .unwrap();
    assert_eq!(kept, "kept");
    drop(connection);
    assert_eq!(tables(&path), ["added", "children", "later", "parents"]);
    // Opened again, it is current, and the older schema now refuses it.
    drop(open(&path, &upgraded()).unwrap());
    assert!(matches!(
        open(&path, &schema()),
        Err(OpenError::Version {
            found: 5,
            expected: 3
        })
    ));
}

#[test]
fn an_upgrade_starts_at_the_version_the_file_is_at() {
    let (_directory, root) = private_directory();
    let path = root.join("store.sqlite3");
    let middle =
        Schema::new("CREATE TABLE parents (id TEXT PRIMARY KEY) STRICT;\nPRAGMA user_version = 4;")
            .unwrap();
    drop(open(&path, &middle).unwrap());
    drop(open(&path, &upgraded()).unwrap());
    // Only the 4 to 5 step ran: the 3 to 4 step's table is not there.
    assert_eq!(tables(&path), ["later", "parents"]);
}

#[test]
fn a_failed_step_rolls_back_every_step_before_it() {
    let (_directory, root) = private_directory();
    let path = root.join("store.sqlite3");
    drop(open(&path, &schema()).unwrap());
    rusqlite_connection(&path)
        .execute_batch("CREATE TABLE later (id TEXT) STRICT;")
        .unwrap();
    assert!(matches!(
        open(&path, &upgraded()),
        Err(OpenError::Upgrade { from: 4, .. })
    ));
    let version: u32 = rusqlite_connection(&path)
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .unwrap();
    assert_eq!(version, 3);
    assert_eq!(tables(&path), ["children", "later", "parents"]);
}

#[test]
fn a_version_no_step_starts_from_is_still_refused() {
    let (_directory, root) = private_directory();
    let path = root.join("store.sqlite3");
    let older =
        Schema::new("CREATE TABLE parents (id TEXT) STRICT;\nPRAGMA user_version = 2;").unwrap();
    drop(open(&path, &older).unwrap());
    assert!(matches!(
        open(&path, &upgraded()),
        Err(OpenError::Version {
            found: 2,
            expected: 5
        })
    ));
    assert_eq!(tables(&path), ["parents"]);
}

#[test]
fn upgrades_must_chain_to_the_schemas_version() {
    static GAP: [Upgrade; 2] = [
        Upgrade::new(3, "PRAGMA user_version = 4;"),
        Upgrade::new(5, "PRAGMA user_version = 6;"),
    ];
    static SHORT: [Upgrade; 1] = [Upgrade::new(3, "PRAGMA user_version = 4;")];
    static WRONG: [Upgrade; 1] = [Upgrade::new(4, "PRAGMA user_version = 6;")];
    let five = || Schema::new(UPGRADED).unwrap();
    for steps in [&GAP[..], &SHORT[..], &WRONG[..]] {
        assert!(matches!(
            five().with_upgrades(steps),
            Err(OpenError::UnversionedSchema)
        ));
    }
    assert!(five().with_upgrades(&STEPS).is_ok());
    assert!(five().with_upgrades(&[]).is_ok());
}

#[test]
fn spec_saved_004_only_a_version_before_the_first_kept_one_starts_again() {
    let from_three = upgraded().starting_again_before(3).unwrap();
    let only_five = (Schema::new(UPGRADED).unwrap())
        .starting_again_before(5)
        .unwrap();
    let again = |schema: &Schema| {
        (-1..=6)
            .filter(|found| schema.starts_again(*found))
            .collect::<Vec<i64>>()
    };
    assert_eq!(again(&from_three), [1, 2]);
    assert_eq!(again(&only_five), [1, 2, 3, 4]);
    assert!(again(&upgraded()).is_empty());
}

#[test]
fn spec_saved_004_a_new_version_without_its_step_is_refused() {
    let five = || Schema::new(UPGRADED).unwrap();
    let after_four = || five().with_upgrades(&STEPS[1..]).unwrap();
    for (schema, first_kept) in [
        (five(), 4),
        (five(), 6),
        (after_four(), 3),
        (after_four(), 5),
        (upgraded(), 4),
    ] {
        assert!(matches!(
            schema.starting_again_before(first_kept),
            Err(OpenError::UnversionedSchema)
        ));
    }
}

#[test]
fn a_failed_upgrade_keeps_wal_mode_and_the_original_contents() {
    let (_directory, root) = private_directory();
    let path = root.join("store.sqlite3");
    drop(open(&path, &schema()).unwrap());
    let connection = rusqlite_connection(&path);
    connection
        .pragma_update(None, "journal_mode", "WAL")
        .unwrap();
    connection
        .execute_batch("INSERT INTO parents VALUES ('kept'); CREATE TABLE later (id TEXT) STRICT;")
        .unwrap();
    connection
        .execute_batch("PRAGMA wal_checkpoint(TRUNCATE);")
        .unwrap();
    let before = std::fs::read(&path).unwrap();
    assert!(matches!(
        open(&path, &upgraded()),
        Err(OpenError::Upgrade { from: 4, .. })
    ));
    assert_eq!(std::fs::read(&path).unwrap(), before);
    assert_eq!(
        connection
            .pragma_query_value(None, "journal_mode", |r| r.get::<_, String>(0))
            .unwrap(),
        "wal"
    );
    assert_eq!(
        connection
            .pragma_query_value(None, "user_version", |r| r.get::<_, u32>(0))
            .unwrap(),
        3
    );
    assert_eq!(
        connection
            .query_row("SELECT id FROM parents", [], |r| r.get::<_, String>(0))
            .unwrap(),
        "kept"
    );
    assert_eq!(tables(&path), ["children", "later", "parents"]);
}

#[test]
fn journal_configuration_failure_reports_the_already_committed_schema() {
    let (_directory, root) = private_directory();
    let path = root.join("store.sqlite3");
    drop(open(&path, &schema()).unwrap());
    let reader = rusqlite_connection(&path);
    reader.pragma_update(None, "journal_mode", "WAL").unwrap();
    reader
        .execute_batch(
            "INSERT INTO parents VALUES ('kept'); PRAGMA wal_checkpoint(TRUNCATE); BEGIN;",
        )
        .unwrap();
    assert_eq!(
        reader
            .query_row("SELECT count(*) FROM parents", [], |r| r.get::<_, u32>(0))
            .unwrap(),
        1
    );
    assert!(matches!(
        open(&path, &upgraded()),
        Err(OpenError::ConfigurationAfterCommit { version: 5, .. })
    ));
    reader.execute_batch("ROLLBACK;").unwrap();
    drop(reader);
    let connection = open(&path, &upgraded()).unwrap();
    assert_eq!(
        connection
            .pragma_query_value(None, "user_version", |r| r.get::<_, u32>(0))
            .unwrap(),
        5
    );
    assert_eq!(
        connection
            .query_row("SELECT id FROM parents", [], |r| r.get::<_, String>(0))
            .unwrap(),
        "kept"
    );
}

#[test]
fn failed_resulting_shape_validation_rolls_back_the_upgrade_chain() {
    let (_directory, root) = private_directory();
    let path = root.join("store.sqlite3");
    drop(open(&path, &schema()).unwrap());
    let connection = rusqlite_connection(&path);
    connection
        .execute_batch("INSERT INTO parents VALUES ('kept');")
        .unwrap();
    drop(connection);
    let before = std::fs::read(&path).unwrap();
    let target = upgraded().with_validation(|connection| {
        connection.prepare("SELECT missing FROM parents")?;
        Ok(())
    });
    assert!(open(&path, &target).is_err());
    assert_eq!(std::fs::read(&path).unwrap(), before);
    assert_eq!(tables(&path), ["children", "parents"]);
    assert_eq!(
        rusqlite_connection(&path)
            .pragma_query_value(None, "user_version", |row| row.get::<_, u32>(0))
            .unwrap(),
        3
    );
}
