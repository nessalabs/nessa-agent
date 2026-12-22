use super::*;
use nessa_local_database::Schema;

const V24: &str = include_str!("../../fixtures/metadata_v24.sql");
const V25: &str = include_str!("../../fixtures/metadata_v25.sql");
const CHANNELS_V14: &str = include_str!("../../fixtures/channels_v14.sql");

fn definitions(sql: &str, ordered: bool) -> (String, Vec<String>) {
    let plain = sql
        .lines()
        .map(|line| line.split("--").next().unwrap_or_default())
        .collect::<Vec<_>>()
        .join(" ");
    let plain = plain.split_whitespace().collect::<Vec<_>>().join(" ");
    let (Some(open), Some(close)) = (plain.find('('), plain.rfind(')')) else {
        return (plain, Vec::new());
    };
    let (mut depth, mut parts, mut part) = (0, Vec::new(), String::new());
    for character in plain[open + 1..close].chars() {
        match character {
            '(' => depth += 1,
            ')' => depth -= 1,
            _ => {}
        }
        if character == ',' && depth == 0 {
            parts.push(std::mem::take(&mut part));
        } else {
            part.push(character);
        }
    }
    parts.push(part);
    let mut parts: Vec<_> = parts.iter().map(|part| part.replace(' ', "")).collect();
    if !ordered {
        parts.sort();
    }
    (plain[close + 1..].trim().to_owned(), parts)
}

#[derive(Debug, PartialEq)]
struct Shape {
    object: String,
    unique: bool,
    table: String,
    columns: Vec<String>,
    tail: String,
    parts: Vec<String>,
}

fn shape(connection: &Connection) -> Vec<Shape> {
    let mut objects = connection
        .prepare(
            "SELECT type || ' ' || name, name, sql, tbl_name FROM sqlite_schema
             WHERE sql IS NOT NULL ORDER BY 1",
        )
        .unwrap();
    let objects = objects
        .query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
            ))
        })
        .unwrap()
        .collect::<Result<Vec<_>, _>>()
        .unwrap();
    objects
        .into_iter()
        .map(|(object, name, sql, table)| {
            let mut columns = connection
                .prepare("SELECT name FROM pragma_table_info(?1) ORDER BY cid")
                .unwrap();
            let columns = columns
                .query_map([&name], |row| row.get(0))
                .unwrap()
                .collect::<Result<Vec<String>, _>>()
                .unwrap();
            let (tail, parts) = definitions(&sql, object.starts_with("index "));
            Shape {
                object,
                unique: sql.starts_with("CREATE UNIQUE"),
                table,
                columns,
                tail,
                parts,
            }
        })
        .collect()
}

fn older(definition: &'static str, rows: &str) -> (tempfile::TempDir, PathBuf) {
    let directory = tempfile::tempdir().unwrap();
    let private = directory.path().join("conversations");
    nessa_local_storage::create_directory(&private).unwrap();
    let path = private.join("metadata.sqlite3");
    let connection = nessa_local_database::open(&path, &Schema::new(definition).unwrap()).unwrap();
    connection.execute_batch(rows).unwrap();
    (directory, path)
}

const CHAT: &str = "11111111-1111-4111-8111-111111111111";

fn rows() -> String {
    format!(
        "INSERT INTO catalogue_owners VALUES ('org', 'person', 'alice', 3);
         INSERT INTO conversations (id, organization_id, owner_kind, owner_id,
             creator_surface, creator_id, creation_action, creation_requested_at_ms, agent, model,
             approval_mode, creation_revision, change_revision, creation_owner_kind,
             creation_owner_id)
         VALUES ('{CHAT}', 'org', 'person', 'alice', 'panel', 'alice', 'create', 1, 'claude', 'm',
             'ask', 1, 3, 'person', 'alice');
         INSERT INTO summaries VALUES ('{CHAT}', 'Kept title', 'last words', 5, 0, NULL);
         INSERT INTO owner_decisions (rowid, conversation_id, ask_id, asked_at_ms, shown_at_ms,
             ask, outcome, settled_at_ms, reason, explained_at_ms)
         VALUES (7, '{CHAT}', 'settled', 10, 10, '{{}}', '{{\"state\":\"decided\"}}', 20, 'why', 30),
                (3, '{CHAT}', 'unstamped', -5, NULL, '{{}}', '{{\"state\":\"decided\"}}', NULL, NULL, NULL),
                (9, '{CHAT}', 'waiting', 40, 40, '{{}}', NULL, NULL, NULL, NULL);
         INSERT INTO decision_settings VALUES ('org', 'alice', 0, 120), ('org', 'bob', 1, 600);
         INSERT INTO helper_settings (organization_id, owner_id, project_id, rev, ask_why)
         VALUES ('org', 'alice', 'project', 4, 0), ('org', 'carol', '', 2, 1);"
    )
}

#[test]
fn an_upgraded_file_has_the_shape_a_new_one_is_given() {
    let fresh = opened();
    for definition in [V24, V25] {
        let (_directory, path) = older(definition, "");
        drop(LocalConversationStore::open(&path).unwrap());
        assert_eq!(
            shape(&Connection::open(&path).unwrap()),
            shape(&Connection::open(&fresh.path).unwrap())
        );
    }
}

#[test]
fn a_channels_file_changes_shape_only_with_its_version_and_a_step() {
    let (_directory, path) = older(CHANNELS_V14, "");
    let connection =
        nessa_local_database::open(&path, &crate::infrastructure::channels::schema().unwrap())
            .unwrap();
    let fresh = tempfile::tempdir().unwrap();
    let private = fresh.path().join("channels");
    nessa_local_storage::create_directory(&private).unwrap();
    let fresh = nessa_local_database::open(
        &private.join("channels.sqlite3"),
        &crate::infrastructure::channels::schema().unwrap(),
    )
    .unwrap();
    assert_eq!(shape(&connection), shape(&fresh));
}

#[tokio::test]
async fn an_older_file_keeps_its_chats() {
    for definition in [V24, V25] {
        let (_directory, path) = older(definition, &rows());
        let store = LocalConversationStore::open(&path).unwrap();
        let (chats, _) = listed(&store, &alice(), false, 10).await;
        assert_eq!(chats, [ConversationId::new(CHAT).unwrap()]);
        drop(store);
        let kept: (String, String, String) = raw(&path)
            .query_row(
                "SELECT title, preview, role FROM summaries JOIN conversations ON id = conversation_id",
                [],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .unwrap();
        assert_eq!(
            kept,
            ("Kept title".into(), "last words".into(), "standard".into())
        );
    }
}

const FULL_V24: &str = "
    INSERT INTO owner_decisions (conversation_id, ask_id, organization_id, project_id, asked_of,
        asked_at_ms, shown_at_ms, ask, outcome, settled_by_principal, settled_at_ms, reason,
        explained_at_ms, changes_json, prediction_json, answer_attempt, auto_pick_paused_at_ms,
        call_pause_ended_at_ms)
    VALUES ('11111111-1111-4111-8111-111111111111', 'full', 'org-d', 'project-d', 'asked',
        101, 102, '{\"a\":1}', '{\"o\":1}', 'settler', 103, 'because', 104, '[1]', '{\"p\":1}',
        'attempt', 105, 106);";
const FULL_V25: &str = "
    INSERT INTO conversations (id, organization_id, owner_kind, owner_id, creator_surface,
        creator_id, creation_action, creation_requested_at_ms, agent, model, approval_mode,
        creation_revision, change_revision, app_namespace, creation_owner_kind, creation_owner_id,
        made_for, role)
    VALUES ('helper', 'org', 'person', 'alice', 'panel', 'maker', 'create', 2, 'codex', 'm2',
        'full', 2, 3, 'space', 'group', 'team', 'app', 'decision_helper');
    INSERT INTO channel_helpers VALUES ('org', 'project', 'alice', 'helper', 7);
    INSERT INTO helper_notes VALUES ('org', 'project', 'alice', 'note', 'words', 'said', 'topic',
        'rule', 2, 'ask', 8, 9);
    UPDATE owner_decisions SET screening_deadline_ms = 107, screening_stakes = 'high',
        screening_why_you = 'why you', screening_note = 'noted', surface_cause = 'verdict',
        reopened_ask_id = 'again', reopened_by = 'opener', reopened_at_ms = 108,
        learn_closed_at_ms = 109, reason_closed_at_ms = 110 WHERE ask_id = 'full';
    INSERT INTO helper_settings (organization_id, owner_id, project_id, rev, screen, send_back,
        ask_why, rule_questions, agent, model)
    VALUES ('org', 'dave', 'project', 6, 0, 1, 0, 0, 'codex', 'm3');";

fn stored(connection: &Connection, tables: &[(String, Vec<String>)]) -> Vec<Vec<String>> {
    tables
        .iter()
        .map(|(table, columns)| {
            let row = columns
                .iter()
                .map(|column| format!("quote({column})"))
                .collect::<Vec<_>>()
                .join(" || '|' || ");
            let mut rows = connection
                .prepare(&format!("SELECT {row} FROM {table} ORDER BY 1"))
                .unwrap();
            let rows = rows.query_map([], |row| row.get(0)).unwrap();
            rows.collect::<Result<Vec<String>, _>>().unwrap()
        })
        .collect()
}

#[test]
fn every_value_an_older_file_holds_is_carried_forward() {
    let full_v25 = format!("{}{FULL_V24}{FULL_V25}", rows());
    for (definition, rows) in [(V24, format!("{}{FULL_V24}", rows())), (V25, full_v25)] {
        let (_directory, path) = older(definition, &rows);
        let tables = {
            let connection = Connection::open(&path).unwrap();
            shape(&connection)
                .into_iter()
                .filter_map(
                    |Shape {
                         object, columns, ..
                     }| {
                        let table = object.strip_prefix("table ")?.to_owned();
                        let columns = columns
                            .into_iter()
                            .filter(|column| {
                                (table.as_str(), column.as_str()) != ("helper_settings", "answer")
                            })
                            .collect();
                        (table != "decision_settings").then_some((table, columns))
                    },
                )
                .collect::<Vec<_>>()
        };
        let before = stored(&Connection::open(&path).unwrap(), &tables);
        drop(LocalConversationStore::open(&path).unwrap());
        let connection = Connection::open(&path).unwrap();
        connection
            .execute(
                "DELETE FROM helper_settings WHERE owner_id IN ('alice', 'bob') AND project_id = ''",
                [],
            )
            .unwrap();
        for ((table, before), after) in tables.iter().zip(before).zip(stored(&connection, &tables))
        {
            assert_eq!(before, after, "{}", table.0);
        }
    }
}

#[test]
fn decisions_keep_their_order_and_owe_the_helper_no_old_turn() {
    let (_directory, path) = older(V24, &rows());
    drop(LocalConversationStore::open(&path).unwrap());
    let connection = raw(&path);
    let mut statement = connection
        .prepare(
            "SELECT rowid, ask_id, learn_closed_at_ms, reason_closed_at_ms
             FROM owner_decisions ORDER BY rowid",
        )
        .unwrap();
    let found = statement
        .query_map([], |row| {
            Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?))
        })
        .unwrap()
        .collect::<Result<Vec<(i64, String, Option<i64>, Option<i64>)>, _>>()
        .unwrap();
    assert_eq!(
        found,
        [
            (3, "unstamped".into(), Some(0), None),
            (7, "settled".into(), Some(20), Some(30)),
            (9, "waiting".into(), None, None),
        ]
    );
}

#[test]
fn the_easy_choice_setting_moves_into_the_helpers_settings() {
    for definition in [V24, V25] {
        let (_directory, path) = older(definition, &rows());
        drop(LocalConversationStore::open(&path).unwrap());
        let connection = raw(&path);
        let mut statement = connection
            .prepare(
                "SELECT owner_id, project_id, rev, ask_why, easy_choices, easy_after_seconds
                 FROM helper_settings ORDER BY owner_id, project_id",
            )
            .unwrap();
        let found = statement
            .query_map([], |row| {
                Ok((
                    row.get(0)?,
                    row.get(1)?,
                    row.get(2)?,
                    row.get(3)?,
                    row.get(4)?,
                    row.get(5)?,
                ))
            })
            .unwrap()
            .collect::<Result<Vec<(String, String, i64, i64, String, i64)>, _>>()
            .unwrap();
        assert_eq!(
            found,
            [
                ("alice".into(), "".into(), 1, 1, "you".into(), 120),
                ("alice".into(), "project".into(), 4, 0, "you".into(), 120),
                ("bob".into(), "".into(), 1, 1, "wait".into(), 600),
                ("carol".into(), "".into(), 2, 1, "wait".into(), 300),
            ]
        );
    }
}
