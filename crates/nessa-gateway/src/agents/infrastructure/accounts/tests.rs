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

/// Every table, index and trigger the file holds, by name, with the
/// statement that made it, quotes and spacing aside.
fn shape(connection: &Connection) -> Vec<(String, String)> {
    let mut statement = connection
        .prepare("SELECT name, sql FROM sqlite_schema WHERE sql IS NOT NULL ORDER BY name")
        .expect("schema query");
    statement
        .query_map([], |row| {
            let sql: String = row.get(1)?;
            Ok((
                row.get(0)?,
                sql.replace('"', "")
                    .split_whitespace()
                    .collect::<Vec<_>>()
                    .join(" "),
            ))
        })
        .expect("schema rows")
        .map(|row| row.expect("schema row"))
        .collect()
}

#[test]
fn a_version_1_store_is_upgraded_with_every_row_kept() {
    let directory = tempfile::tempdir().expect("temporary directory");
    let path = agent_accounts_path(directory.path());
    nessa_local_storage::create_directory(path.parent().expect("parent")).expect("store directory");
    {
        let old = nessa_local_database::open(
            &path,
            &Schema::new(include_str!("schema_v1.test.sql")).expect("version 1 schema"),
        )
        .expect("version 1 store");
        insert(
            &old, "claude", "default", None, "Default", "default", "active",
        )
        .expect("default");
        insert(
            &old,
            "claude",
            "acct_abcde23456",
            Some("p1"),
            "Work",
            "apiKey",
            "active",
        )
        .expect("work");
        old.execute(
            "INSERT INTO agent_account_changes (change, agent, account, principal, role, surface, committed_at_ms, request_id, kind, label_after) \
             VALUES ('added', 'claude', 'acct_abcde23456', 'p1', 'member', 'app', 7, 'r1', 'apiKey', 'Work')",
            [],
        )
        .expect("an add's record");
    }
    let upgraded = open(&path).expect("version 1 store opens upgraded");
    let version: i64 = upgraded
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .expect("version");
    assert_eq!(version, 3);
    let rows: Vec<(String, i64)> = upgraded
        .prepare("SELECT id, key_set FROM agent_accounts ORDER BY id")
        .expect("rows")
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
        .expect("rows")
        .map(|row| row.expect("row"))
        .collect();
    assert_eq!(
        rows,
        vec![("acct_abcde23456".to_owned(), 0), ("default".to_owned(), 0)]
    );
    let kept: (i64, String) = upgraded
        .query_row(
            "SELECT sequence, request_id FROM agent_account_changes WHERE change = 'added'",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .expect("the add's record is kept");
    assert_eq!(kept, (1, "r1".to_owned()));
    upgraded
        .execute(
            "INSERT INTO agent_account_changes (change, agent, account, principal, role, surface, committed_at_ms, request_id, revision, key_fingerprint) \
             VALUES ('keySet', 'claude', 'acct_abcde23456', 'p1', 'member', 'app', 8, 'r2', 2, ?1)",
            params!["a".repeat(64)],
        )
        .expect("the upgraded log takes a key change");
    upgraded
        .execute(
            "UPDATE agent_accounts SET key_set = 1 WHERE id = 'acct_abcde23456'",
            [],
        )
        .expect("an apiKey row takes the key flag");
    assert!(upgraded
        .execute(
            "UPDATE agent_accounts SET key_set = 1 WHERE id = 'default'",
            []
        )
        .is_err());
    let (_fresh_directory, fresh) = store();
    assert_eq!(shape(&upgraded), shape(&fresh));
}

#[test]
fn a_version_2_store_is_upgraded_to_take_removals_with_every_row_kept() {
    let directory = tempfile::tempdir().expect("temporary directory");
    let path = agent_accounts_path(directory.path());
    nessa_local_storage::create_directory(path.parent().expect("parent")).expect("store directory");
    {
        let old = nessa_local_database::open(
            &path,
            &Schema::new(include_str!("schema_v2.test.sql")).expect("version 2 schema"),
        )
        .expect("version 2 store");
        insert(
            &old,
            "claude",
            "acct_abcde23456",
            Some("p1"),
            "Work",
            "apiKey",
            "active",
        )
        .expect("work");
        old.execute(
            "INSERT INTO agent_account_changes (change, agent, account, principal, role, surface, committed_at_ms, request_id, revision, key_fingerprint) \
             VALUES ('keySet', 'claude', 'acct_abcde23456', 'p1', 'member', 'app', 8, 'r2', 2, ?1)",
            params!["b".repeat(64)],
        )
        .expect("a key change's record");
    }
    let upgraded = open(&path).expect("version 2 store opens upgraded");
    let kept: (String, String) = upgraded
        .query_row(
            "SELECT request_id, key_fingerprint FROM agent_account_changes WHERE change = 'keySet'",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .expect("the key change's record is kept");
    assert_eq!(kept, ("r2".to_owned(), "b".repeat(64)));
    upgraded
        .execute(
            "INSERT INTO agent_account_changes (change, agent, account, principal, role, surface, committed_at_ms, logout) \
             VALUES ('removed', 'claude', 'acct_abcde23456', 'p1', 'registry', 'removal', 9, 'skipped')",
            [],
        )
        .expect("the upgraded log takes a removal");
    let (_fresh_directory, fresh) = store();
    assert_eq!(shape(&upgraded), shape(&fresh));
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

mod registry_adapters {
    use super::super::{
        agent_accounts_path, CedarAgentAccountPolicy, DiskAccountFolders, SqliteAgentAccounts,
        SystemProcessGroups,
    };
    use crate::agents::application::{
        AccountCaller, AccountCommandError, AccountFolders, AccountIds, AddAccount, AdmissionParts,
        AgentAccounts,
    };
    use crate::agents::infrastructure::accounts::RandomAccountIds;
    use nessa_auth::domain::PrincipalId;
    use nessa_types::agents::accounts::AgentAccountId;
    use nessa_types::agents::{AccountKind, AgentId};

    fn person(id: &str) -> PrincipalId {
        PrincipalId::new(id).expect("principal")
    }

    fn registry(data: &std::path::Path) -> AgentAccounts {
        let store = SqliteAgentAccounts::open(&agent_accounts_path(data)).expect("store");
        let accounts = AgentAccounts::new(
            Box::new(store.clone()),
            Box::new(CedarAgentAccountPolicy::new().expect("policy")),
            Box::new(DiskAccountFolders::new(data)),
            Box::new(RandomAccountIds),
            vec![AgentId::CLAUDE, AgentId::CODEX],
            AdmissionParts {
                records: Box::new(store),
                groups: Box::new(SystemProcessGroups),
                gateway_run: format!("run-{}", std::process::id()),
                now_ms: || 0,
            },
        );
        accounts.start().expect("start");
        accounts
    }

    fn caller(id: &str) -> AccountCaller {
        AccountCaller {
            principal: person(id),
            role: "member".to_owned(),
            active: true,
            surface: format!("cred_{id}"),
        }
    }

    type Change = (String, String, String, Option<String>, Option<String>);

    fn changes(data: &std::path::Path) -> Vec<Change> {
        let connection =
            nessa_local_database::rusqlite::Connection::open(agent_accounts_path(data))
                .expect("read");
        let mut statement = connection
            .prepare(
                "SELECT change, principal, surface, label_before, label_after \
                 FROM agent_account_changes ORDER BY sequence",
            )
            .expect("changes");
        statement
            .query_map([], |row| {
                Ok((
                    row.get(0)?,
                    row.get(1)?,
                    row.get(2)?,
                    row.get(3)?,
                    row.get(4)?,
                ))
            })
            .expect("rows")
            .collect::<Result<_, _>>()
            .expect("rows")
    }

    #[test]
    fn each_change_commits_with_its_record_or_not_at_all() {
        let data = tempfile::tempdir().expect("data");
        let accounts = registry(data.path());
        let work = accounts.add(add("Work", "r1")).expect("work");
        let job = accounts
            .rename(
                &caller("p1"),
                AgentId::CODEX,
                work.id(),
                "Job",
                work.revision(),
            )
            .expect("rename");
        assert_eq!(accounts.add(add("Work", "r1")), Ok(job.clone()));
        assert_eq!(
            accounts.add(add("Job", "r1")),
            Err(AccountCommandError::RequestReused)
        );
        accounts
            .set_default(&caller("p1"), AgentId::CODEX, work.id())
            .expect("default");
        let some = |text: &str| Some(text.to_owned());
        assert_eq!(
            changes(data.path()),
            vec![
                (
                    "added".into(),
                    "p1".into(),
                    "cred_p1".into(),
                    None,
                    some("Work")
                ),
                (
                    "renamed".into(),
                    "p1".into(),
                    "cred_p1".into(),
                    some("Work"),
                    some("Job")
                ),
                (
                    "defaultChosen".into(),
                    "p1".into(),
                    "cred_p1".into(),
                    None,
                    None
                ),
            ]
        );
        nessa_local_database::rusqlite::Connection::open(agent_accounts_path(data.path()))
            .expect("open")
            .execute_batch(
                "CREATE TRIGGER refuse BEFORE INSERT ON agent_account_changes \
                 BEGIN SELECT RAISE(ABORT, 'refused'); END;",
            )
            .expect("trigger");
        assert_eq!(
            accounts.add(add("Home", "r2")),
            Err(AccountCommandError::Unavailable)
        );
        assert_eq!(
            accounts.rename(
                &caller("p1"),
                AgentId::CODEX,
                work.id(),
                "Again",
                job.revision()
            ),
            Err(AccountCommandError::Unavailable)
        );
        let default = AgentAccountId::default_account();
        assert_eq!(
            accounts.set_default(&caller("p1"), AgentId::CODEX, &default),
            Err(AccountCommandError::Unavailable)
        );
        let listed = accounts.list(&caller("p1")).expect("list");
        let codex: Vec<_> = listed
            .iter()
            .filter(|view| view.account.agent() == AgentId::CODEX)
            .map(|view| (view.account.label().as_str().to_owned(), view.is_default))
            .collect();
        assert_eq!(
            codex,
            vec![("Default".to_owned(), false), ("Job".to_owned(), true)]
        );
        assert_eq!(changes(data.path()).len(), 3);
        let folders = std::fs::read_dir(data.path().join("accounts").join("codex"))
            .expect("folders")
            .count();
        assert_eq!(folders, 1, "the refused add deleted its folder");
    }

    #[derive(Default)]
    struct Keys(std::sync::Mutex<std::collections::BTreeMap<String, Vec<u8>>>);

    impl crate::agents::application::AccountKeys for Keys {
        fn read(
            &self,
            _: AgentId,
            id: &AgentAccountId,
        ) -> Result<Option<zeroize::Zeroizing<Vec<u8>>>, crate::agents::application::KeyFailed>
        {
            Ok(self
                .0
                .lock()
                .unwrap()
                .get(id.as_str())
                .cloned()
                .map(zeroize::Zeroizing::new))
        }
        fn write(
            &self,
            _: AgentId,
            id: &AgentAccountId,
            key: &[u8],
        ) -> Result<(), crate::agents::application::KeyFailed> {
            self.0
                .lock()
                .unwrap()
                .insert(id.as_str().to_owned(), key.to_vec());
            Ok(())
        }
        fn delete(
            &self,
            _: AgentId,
            id: &AgentAccountId,
        ) -> Result<(), crate::agents::application::KeyFailed> {
            self.0.lock().unwrap().remove(id.as_str());
            Ok(())
        }
    }

    #[test]
    fn a_key_change_is_recorded_on_the_row_without_the_key() {
        use crate::agents::application::{AgentCredentialSource, SetKey};
        let data = tempfile::tempdir().expect("data");
        let accounts = registry(data.path()).with_keys(std::sync::Arc::new(Keys::default()));
        let me = caller("p1");
        let made = accounts
            .add(AddAccount {
                agent: AgentId::CLAUDE,
                kind: AccountKind::ApiKey,
                ..add("Work key", "r1")
            })
            .expect("add");
        let asked = |key: &'static str, request: &'static str| SetKey {
            caller: &me,
            agent: AgentId::CLAUDE,
            id: made.id(),
            key,
            expected_revision: made.revision(),
            request_id: request,
        };
        let keyed = accounts.set_key(asked("sk-one", "k1")).expect("set");
        assert!(keyed.key_set());
        assert_eq!(accounts.set_key(asked("sk-one", "k1")), Ok(keyed.clone()));
        assert_eq!(
            accounts.set_key(asked("sk-two", "k1")),
            Err(AccountCommandError::RequestReused)
        );
        assert_eq!(
            accounts.set_key(asked("sk-two", "k2")),
            Err(AccountCommandError::RevisionMoved)
        );
        let listed = accounts.list(&me).expect("list");
        let row = listed
            .iter()
            .find(|view| view.account.id() == made.id())
            .expect("row");
        assert_eq!(
            row.account, keyed,
            "the store keeps the flag and the revision"
        );
        let key = accounts
            .launch(AgentId::CLAUDE, made.id())
            .expect("launch")
            .key
            .expect("key");
        let Ok(Some(read)) = key.read(AgentId::CLAUDE) else {
            panic!("the key store answers the key");
        };
        assert_eq!(read.expose(), "sk-one");
        let recorded = changes(data.path());
        assert_eq!(
            recorded.last().map(|change| change.0.as_str()),
            Some("keySet")
        );
        let fingerprint: String =
            nessa_local_database::rusqlite::Connection::open(agent_accounts_path(data.path()))
                .expect("read")
                .query_row(
                    "SELECT key_fingerprint FROM agent_account_changes WHERE change = 'keySet'",
                    [],
                    |row| row.get(0),
                )
                .expect("fingerprint");
        assert_eq!(fingerprint.len(), 64);
        assert!(!fingerprint.contains("sk-one"));
    }

    #[test]
    fn a_removal_marks_the_row_then_deletes_folder_and_row_with_its_records() {
        let data = tempfile::tempdir().expect("data");
        let accounts = std::sync::Arc::new(registry(data.path()));
        let me = caller("p1");
        let made = accounts.add(add("Work", "r1")).expect("add");
        let folder = DiskAccountFolders::new(data.path()).path(AgentId::CODEX, made.id());
        assert!(folder.exists());
        assert_eq!(
            accounts.remove(&me, AgentId::CODEX, made.id(), made.revision() + 1),
            Err(AccountCommandError::RevisionMoved)
        );
        let marked = accounts
            .remove(&me, AgentId::CODEX, made.id(), made.revision())
            .expect("marked");
        assert_eq!(marked.revision(), made.revision() + 1);
        assert_eq!(
            registry(data.path()).removals_left(),
            Ok(vec![(AgentId::CODEX, made.id().clone())]),
            "the mark survives a restart"
        );
        assert_eq!(
            accounts.finish_removal(AgentId::CODEX, made.id()),
            Ok(Some(crate::agents::application::LogoutOutcome::Skipped)),
            "no installed program: nothing to sign out"
        );
        assert!(!folder.exists());
        assert!(accounts
            .list(&me)
            .expect("list")
            .iter()
            .all(|view| view.account.id() != made.id()));
        let recorded: Vec<(String, Option<i64>, Option<String>)> = {
            let connection =
                nessa_local_database::rusqlite::Connection::open(agent_accounts_path(data.path()))
                    .expect("read");
            let mut statement = connection
                .prepare(
                    "SELECT change, revision, logout FROM agent_account_changes \
                     WHERE change IN ('removing', 'removed') ORDER BY sequence",
                )
                .expect("changes");
            statement
                .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
                .expect("rows")
                .collect::<Result<_, _>>()
                .expect("rows")
        };
        assert_eq!(
            recorded,
            vec![
                (
                    "removing".to_owned(),
                    Some(i64::try_from(marked.revision()).expect("revision")),
                    None
                ),
                ("removed".to_owned(), None, Some("skipped".to_owned())),
            ]
        );
        assert_eq!(
            accounts
                .add(add("Work", "r2"))
                .map(|again| again.id() == made.id()),
            Ok(false),
            "the label is free again and the id is never reused"
        );
    }

    #[test]
    fn the_store_keeps_a_key_flag_only_on_an_api_key_account() {
        let data = tempfile::tempdir().expect("data");
        let _ = registry(data.path());
        let connection =
            nessa_local_database::rusqlite::Connection::open(agent_accounts_path(data.path()))
                .expect("open");
        let refused = connection.execute(
            "UPDATE agent_accounts SET key_set = 1 WHERE id = 'default'",
            [],
        );
        assert!(refused.is_err(), "a default row keeps no key");
    }

    fn add(label: &str, request: &str) -> AddAccount {
        AddAccount {
            caller: caller("p1"),
            agent: AgentId::CODEX,
            label: label.to_owned(),
            kind: AccountKind::Folder,
            request_id: request.to_owned(),
        }
    }

    #[test]
    fn rows_survive_a_restart_and_list_default_first_then_in_added_order() {
        let data = tempfile::tempdir().expect("data");
        let first = {
            let accounts = registry(data.path());
            let work = accounts.add(add("Work", "r1")).expect("work");
            let home = accounts.add(add("Home", "r2")).expect("home");
            accounts
                .set_default(&caller("p1"), AgentId::CODEX, home.id())
                .expect("default");
            (work, home)
        };
        let accounts = registry(data.path());
        let listed = accounts.list(&caller("p1")).expect("list");
        let names: Vec<_> = listed
            .iter()
            .map(|view| {
                (
                    view.account.agent().name(),
                    view.account.label().as_str().to_owned(),
                    view.is_default,
                )
            })
            .collect();
        assert_eq!(
            names,
            vec![
                ("claude", "Default".to_owned(), false),
                ("codex", "Default".to_owned(), false),
                ("codex", "Work".to_owned(), false),
                ("codex", "Home".to_owned(), true),
            ]
        );
        assert_eq!(listed[2].account, first.0);
        assert_eq!(accounts.add(add("Work", "r1")).expect("retry"), first.0);
        assert_eq!(
            accounts.add(add("Work", "r3")),
            Err(AccountCommandError::LabelTaken)
        );
        let renamed = accounts
            .rename(&caller("p1"), AgentId::CODEX, first.1.id(), "Work", 1)
            .err();
        assert_eq!(renamed, Some(AccountCommandError::LabelTaken));
        assert_eq!(
            accounts
                .rename(&caller("p1"), AgentId::CODEX, first.1.id(), "Personal", 1)
                .expect("rename")
                .revision(),
            2
        );
        assert_eq!(
            accounts.rename(&caller("p1"), AgentId::CODEX, first.1.id(), "Again", 1),
            Err(AccountCommandError::RevisionMoved)
        );
        assert_eq!(
            accounts.set_default(&caller("p2"), AgentId::CODEX, first.0.id()),
            Err(AccountCommandError::NotFound)
        );
    }

    #[test]
    fn a_label_is_free_only_if_neither_default_nor_the_person_holds_it() {
        let data = tempfile::tempdir().expect("data");
        let accounts = registry(data.path());
        assert_eq!(
            accounts.add(add("Default", "r1")),
            Err(AccountCommandError::LabelTaken)
        );
        let work = accounts.add(add("Work", "r2")).expect("work");
        assert_eq!(
            accounts.rename(&caller("p1"), AgentId::CODEX, work.id(), "Default", 1),
            Err(AccountCommandError::LabelTaken)
        );
        let admin = AccountCaller {
            role: "admin".to_owned(),
            ..caller("p1")
        };
        let default = AgentAccountId::default_account();
        assert_eq!(
            accounts.rename(&admin, AgentId::CODEX, &default, "Work", 0),
            Err(AccountCommandError::LabelTaken)
        );
        let other = AddAccount {
            caller: caller("p2"),
            ..add("Theirs", "r3")
        };
        accounts.add(other).expect("p2 adds");
        assert_eq!(
            accounts.rename(&admin, AgentId::CODEX, &default, "Theirs", 0),
            Err(AccountCommandError::LabelTaken)
        );
    }

    #[test]
    fn one_person_adds_at_most_the_cap_and_a_refused_add_leaves_no_folder() {
        use crate::agents::application::MAX_OWN_ACCOUNTS;
        let data = tempfile::tempdir().expect("data");
        let accounts = registry(data.path());
        for index in 0..MAX_OWN_ACCOUNTS {
            accounts
                .add(add(&format!("Account {index}"), &format!("r{index}")))
                .expect("under the cap");
        }
        assert_eq!(
            accounts.add(add("One more", "over")),
            Err(AccountCommandError::TooMany)
        );
        let folders = DiskAccountFolders::new(data.path());
        assert_eq!(folders.listed().expect("listed").len(), MAX_OWN_ACCOUNTS);
        let listed = accounts.list(&caller("p1")).expect("list");
        assert_eq!(listed.len(), MAX_OWN_ACCOUNTS + 2);
    }

    #[test]
    fn a_folder_is_private_and_the_start_sweep_deletes_one_with_no_row() {
        let data = tempfile::tempdir().expect("data");
        let accounts = registry(data.path());
        let work = accounts.add(add("Work", "r1")).expect("work");
        let folders = DiskAccountFolders::new(data.path());
        let path = folders.path(AgentId::CODEX, work.id());
        assert!(path.is_dir());
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&path)
                .expect("folder")
                .permissions()
                .mode();
            assert_eq!(mode & 0o777, 0o700);
        }
        let orphan = RandomAccountIds.next();
        folders.make(AgentId::CLAUDE, &orphan).expect("orphan");
        std::fs::write(folders.path(AgentId::CLAUDE, &orphan).join("x"), b"x").expect("file");
        std::fs::create_dir_all(data.path().join("accounts").join("nobody").join("x"))
            .expect("foreign");
        drop(accounts);
        registry(data.path());
        assert!(path.is_dir());
        assert!(!folders.path(AgentId::CLAUDE, &orphan).exists());
        assert!(data.path().join("accounts").join("nobody").is_dir());
        assert_eq!(
            folders.delete(AgentId::CLAUDE, &AgentAccountId::default_account()),
            Err(crate::agents::application::FolderFailed)
        );
    }
}
