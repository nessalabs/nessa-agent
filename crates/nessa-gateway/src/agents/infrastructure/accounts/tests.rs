use super::*;
use nessa_local_database::rusqlite::params;

fn store() -> (tempfile::TempDir, Connection) {
    let directory = tempfile::tempdir().expect("temporary directory");
    let path = agent_accounts_path(directory.path());
    nessa_local_storage::create_directory(path.parent().expect("parent")).expect("store directory");
    let connection = open(&path).expect("store opens");
    (directory, connection)
}

fn insert(
    connection: &Connection,
    agent: &str,
    id: &str,
    owner: Option<&str>,
    label: &str,
    kind: &str,
    state: &str,
) -> nessa_local_database::rusqlite::Result<usize> {
    connection.execute(
        "INSERT INTO agent_accounts (agent, id, owner, label, kind, state, revision) VALUES (?1, ?2, ?3, ?4, ?5, ?6, 1)",
        params![agent, id, owner, label, kind, state],
    )
}

fn seeded() -> (tempfile::TempDir, Connection) {
    let (directory, connection) = store();
    insert(
        &connection,
        "claude",
        "default",
        None,
        "Default",
        "default",
        "active",
    )
    .expect("default");
    insert(
        &connection,
        "claude",
        "acct_abcde23456",
        Some("p1"),
        "Work",
        "folder",
        "active",
    )
    .expect("work");
    (directory, connection)
}

#[test]
fn the_default_row_is_shared_built_in_and_never_removing() {
    let (_directory, connection) = store();
    assert!(insert(
        &connection,
        "claude",
        "default",
        Some("p1"),
        "D",
        "default",
        "active"
    )
    .is_err());
    assert!(insert(
        &connection,
        "claude",
        "default",
        None,
        "D",
        "folder",
        "active"
    )
    .is_err());
    assert!(insert(
        &connection,
        "claude",
        "default",
        None,
        "D",
        "default",
        "removing"
    )
    .is_err());
    assert!(insert(
        &connection,
        "claude",
        "acct_abcde23456",
        None,
        "W",
        "folder",
        "active"
    )
    .is_err());
    assert!(insert(
        &connection,
        "claude",
        "acct_abcde23456",
        Some("p1"),
        "W",
        "default",
        "active"
    )
    .is_err());
    insert(
        &connection,
        "claude",
        "default",
        None,
        "D",
        "default",
        "active",
    )
    .expect("default");
    insert(
        &connection,
        "codex",
        "default",
        None,
        "D",
        "default",
        "active",
    )
    .expect("each agent has one");
}

#[test]
fn ids_are_well_formed_and_never_reused() {
    let (_directory, connection) = seeded();
    for bad in ["acct_ABCDE23456", "acct_abcde2345", "acct_abcde23451", "x"] {
        assert!(
            insert(
                &connection,
                "claude",
                bad,
                Some("p1"),
                bad,
                "folder",
                "active"
            )
            .is_err(),
            "{bad}"
        );
    }
    assert!(insert(
        &connection,
        "codex",
        "acct_abcde23456",
        Some("p1"),
        "Other",
        "folder",
        "active"
    )
    .is_err());
    connection
        .execute(
            "DELETE FROM agent_accounts WHERE id = 'acct_abcde23456'",
            [],
        )
        .expect("removal deletes the row");
    let used: i64 = connection
        .query_row(
            "SELECT count(*) FROM agent_account_ids_used WHERE id = 'acct_abcde23456'",
            [],
            |row| row.get(0),
        )
        .expect("count");
    assert_eq!(used, 1);
}

#[test]
fn labels_are_unique_per_agent_and_owner_while_removing() {
    let (_directory, connection) = seeded();
    assert!(insert(
        &connection,
        "claude",
        "acct_bbbbb23456",
        Some("p1"),
        "Work",
        "folder",
        "active"
    )
    .is_err());
    insert(
        &connection,
        "claude",
        "acct_bbbbb23456",
        Some("p2"),
        "Work",
        "folder",
        "active",
    )
    .expect("another person");
    insert(
        &connection,
        "codex",
        "acct_ccccc23456",
        Some("p1"),
        "Work",
        "folder",
        "active",
    )
    .expect("another agent");
    connection
        .execute(
            "UPDATE agent_accounts SET state = 'removing' WHERE id = 'acct_abcde23456'",
            [],
        )
        .expect("mark removing");
    assert!(insert(
        &connection,
        "claude",
        "acct_ddddd23456",
        Some("p1"),
        "Work",
        "folder",
        "active"
    )
    .is_err());
}

#[test]
fn marking_removing_clears_it_as_anyones_default() {
    let (_directory, connection) = seeded();
    connection
        .execute(
            "INSERT INTO agent_account_defaults (owner, agent, account) VALUES ('p1', 'claude', 'acct_abcde23456')",
            [],
        )
        .expect("default");
    connection
        .execute(
            "UPDATE agent_accounts SET state = 'removing' WHERE id = 'acct_abcde23456'",
            [],
        )
        .expect("mark removing");
    let left: i64 = connection
        .query_row("SELECT count(*) FROM agent_account_defaults", [], |row| {
            row.get(0)
        })
        .expect("count");
    assert_eq!(left, 0);
}

#[test]
fn a_row_with_process_records_cannot_be_deleted() {
    let (_directory, connection) = seeded();
    connection
        .execute(
            "INSERT INTO agent_account_processes (agent, account, purpose, gateway_run, admitted_at_ms) VALUES ('claude', 'acct_abcde23456', 'turn', 'run-1', 1)",
            [],
        )
        .expect("record");
    assert!(connection
        .execute(
            "DELETE FROM agent_accounts WHERE id = 'acct_abcde23456'",
            []
        )
        .is_err());
}

#[test]
fn a_process_record_names_a_known_purpose_and_its_group_with_its_start() {
    let (_directory, connection) = seeded();
    let record = |purpose: &str, group: Option<i64>, start: Option<i64>| {
        connection.execute(
            "INSERT INTO agent_account_processes (agent, account, purpose, gateway_run, process_group, process_start, admitted_at_ms) VALUES ('claude', 'acct_abcde23456', ?1, 'run-1', ?2, ?3, 1)",
            params![purpose, group, start],
        )
    };
    assert!(record("housekeeping", None, None).is_err());
    assert!(record("turn", Some(42), None).is_err());
    assert!(record("turn", Some(0), Some(7)).is_err());
    record("erase", Some(42), Some(7)).expect("spawned record");
    assert!(connection
        .execute(
            "INSERT INTO agent_account_processes (agent, account, purpose, gateway_run, admitted_at_ms) VALUES ('claude', 'acct_zzzzz23456', 'turn', 'run-1', 1)",
            [],
        )
        .is_err());
}

#[test]
fn every_label_the_domain_accepts_fits_the_wire() {
    let schema: serde_json::Value =
        serde_json::from_str(include_str!("../../../../../../protocol/product/v1.json"))
            .expect("schema");
    let longest = "\u{10FFFF}".repeat(crate::agents::domain::accounts::LABEL_MAX_CHARS);
    assert!(crate::agents::domain::accounts::AccountLabel::parse(&longest).is_ok());
    for shape in [
        "AgentAccount",
        "AgentAccountAddParams",
        "AgentAccountRenameParams",
    ] {
        let label = &schema["$defs"][shape]["properties"]["label"];
        assert_eq!(
            label["maxLength"],
            crate::agents::domain::accounts::LABEL_MAX_CHARS,
            "{shape}"
        );
        assert!(
            label["x-utf8MaxBytes"].as_u64().expect("byte bound") >= longest.len() as u64,
            "{shape}"
        );
    }
}
