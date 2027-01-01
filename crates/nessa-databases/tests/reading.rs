use nessa_databases::{answer, answer_within};
use nessa_databases_talk::{
    Answer, Asked, Database, Engine, Filter, Found, Order, Question, Refusal, Rows, Sort,
    TableName, Test, MAX_ANSWER_BYTES, MOST_FOR_THE_PROGRAM, QUESTION_VARIABLE,
};
use std::fs;
use std::path::Path;
use std::time::Duration;
use tempfile::TempDir;

fn put(folder: &Path, name: &str, text: &str) {
    let at = folder.join(name);
    fs::create_dir_all(at.parent().expect("parent")).expect("folder");
    fs::write(at, text).expect("written");
}

fn sqlite(folder: &Path, name: &str, sql: &str) {
    rusqlite::Connection::open(folder.join(name))
        .and_then(|connection| connection.execute_batch(sql))
        .expect("made");
}

fn find(folder: &Path) -> Vec<Database> {
    match answer(&Question::Find {
        folder: folder.display().to_string(),
    }) {
        Answer::Found { found } => found.databases,
        other => panic!("{other:?}"),
    }
}

fn found(folder: &Path) -> (Vec<String>, bool) {
    match answer(&Question::Find {
        folder: folder.display().to_string(),
    }) {
        Answer::Found { found } => (
            found.databases.into_iter().map(|one| one.name).collect(),
            found.has_more,
        ),
        other => panic!("{other:?}"),
    }
}

struct Place {
    folder: TempDir,
    database: Database,
}

impl Place {
    fn sqlite(sql: &str) -> Self {
        let folder = tempfile::tempdir().expect("folder");
        sqlite(folder.path(), "dev.db", sql);
        let database = find(folder.path()).remove(0);
        Self { folder, database }
    }

    fn postgres(test: &str, sql: &str) -> Option<Self> {
        let url = std::env::var("NESSA_POSTGRES_URL").ok()?;
        let name = format!("nessa_reads_{test}_{}", std::process::id());
        let (server, _) = url.rsplit_once('/').expect("a name");
        let mine = format!("{server}/{name}");
        run(&url, &format!("DROP DATABASE IF EXISTS {name}"));
        run(&url, &format!("CREATE DATABASE {name}"));
        run(&mine, sql);
        let folder = tempfile::tempdir().expect("folder");
        put(folder.path(), ".env", &format!("DATABASE_URL={mine}"));
        let database = find(folder.path()).remove(0);
        Some(Self { folder, database })
    }

    fn ask(&self, asked: Asked, from: usize) -> Answer {
        answer_within(
            &Question::Rows {
                folder: self.folder.path().display().to_string(),
                database: self.database.clone(),
                asked,
                from,
            },
            Duration::from_secs(1),
        )
    }

    fn sql(&self, sql: &str) -> Answer {
        self.ask(Asked::Sql { sql: sql.into() }, 0)
    }

    fn tables(&self) -> Vec<TableName> {
        match answer(&Question::Tables {
            folder: self.folder.path().display().to_string(),
            database: self.database.clone(),
        }) {
            Answer::Tables { tables } => tables.tables,
            other => panic!("{other:?}"),
        }
    }

    fn filtered(&self, column: &str, test: Test, value: Option<&str>) -> Answer {
        self.ask(
            Asked::Table {
                schema: None,
                table: "t".into(),
                filters: vec![Filter {
                    column: column.into(),
                    test,
                    value: value.map(String::from),
                }],
                order: None,
            },
            0,
        )
    }
}

fn run(url: &str, sql: &str) {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("runtime")
        .block_on(async {
            let (client, connection) = tokio_postgres::connect(url, tokio_postgres::NoTls)
                .await
                .expect("connected");
            tokio::spawn(connection);
            client.batch_execute(sql).await.expect(sql);
        });
}

fn whole(order: Option<(&str, Sort)>) -> Asked {
    Asked::Table {
        schema: None,
        table: "t".into(),
        filters: Vec::new(),
        order: order.map(|(column, sort)| Order {
            column: column.into(),
            sort,
        }),
    }
}

fn asked(table: &str) -> Asked {
    Asked::Table {
        schema: None,
        table: table.into(),
        filters: Vec::new(),
        order: None,
    }
}

fn rows(answer: Answer) -> Rows {
    match answer {
        Answer::Rows { rows } => rows,
        other => panic!("{other:?}"),
    }
}

fn first(answer: Answer) -> Vec<String> {
    rows(answer)
        .rows
        .iter()
        .map(|row| row[0].text.clone().unwrap_or("NULL".into()))
        .collect()
}

fn message(answer: Answer) -> String {
    match answer {
        Answer::Refused {
            refusal: Refusal::Query(message),
        } => message,
        other => panic!("{other:?}"),
    }
}

const SMALL: &str =
    "CREATE TABLE t (id integer PRIMARY KEY, a text); INSERT INTO t VALUES (1, 'x'), (2, NULL);";

#[test]
fn spec_database_001_env_files_and_sqlite_files() {
    let folder = tempfile::tempdir().expect("folder");
    let at = folder.path();
    put(at, ".env", "DATABASE_URL=postgres://ada:hunter2@localhost/shop\nLIVE=postgres://ada:hunter2@db.example.com/shop");
    put(
        at,
        ".env.local",
        "AGAIN=postgresql://bob@localhost/shop?schema=public",
    );
    put(
        at,
        ".env.example",
        "DATABASE_URL=postgres://localhost/example",
    );
    put(at, "web/.env", "DATABASE_URL=postgres://localhost:5433/web");
    put(
        at,
        "apps/web/deep/app/.env",
        "DATABASE_URL=postgres://localhost/deep",
    );
    put(
        at,
        "apps/web/api/.env",
        "DATABASE_URL=postgres://localhost/api",
    );
    put(
        at,
        "node_modules/.env",
        "DATABASE_URL=postgres://localhost/module",
    );
    sqlite(at, "dev.sqlite", SMALL);
    fs::create_dir(at.join("prisma")).expect("folder");
    sqlite(&at.join("prisma"), "dev.db", SMALL);
    put(at, "not.db", "words");
    put(at, "empty.db", "");
    let found = find(at);
    let said: Vec<_> = found
        .iter()
        .map(|one| (one.source.as_str(), one.name.as_str(), one.is_here))
        .collect();
    assert_eq!(
        said,
        [
            (".env#DATABASE_URL", "shop", true),
            (".env#LIVE", "shop", false),
            ("dev.sqlite", "dev.sqlite", true),
            ("prisma/dev.db", "dev.db", true),
            ("web/.env#DATABASE_URL", "web", true),
            ("apps/web/api/.env#DATABASE_URL", "api", true),
        ]
    );
    let told = serde_json::to_string(&found).expect("json");
    assert!(!told.contains("ada") && !told.contains("hunter2"), "{told}");
}

#[test]
fn spec_serverdata_007_read_as_it_was_copied() {
    let folder = tempfile::tempdir().expect("folder");
    let at = folder.path();
    put(at, "web/.env", "DB_PORT=5433");
    let local =
        "A=postgres://localhost:${DB_PORT}/shop\nB=jdbc:postgresql://localhost/${NONE:-java}\nC=$A";
    put(at, "web/.env.local", local);
    let found = find(at);
    let said = found
        .iter()
        .map(|one| (one.source.as_str(), one.name.as_str(), one.port));
    assert_eq!(
        said.collect::<Vec<_>>(),
        [
            ("web/.env.local#A", "shop", Some(5433)),
            ("web/.env.local#B", "java", Some(5432)),
        ]
    );
}

#[cfg(unix)]
#[test]
fn spec_database_001_link_out_of_the_folder() {
    let outside = tempfile::tempdir().expect("folder");
    put(
        outside.path(),
        ".env",
        "DATABASE_URL=postgres://localhost/out",
    );
    sqlite(outside.path(), "out.db", SMALL);
    let folder = tempfile::tempdir().expect("folder");
    let at = folder.path();
    std::os::unix::fs::symlink(outside.path().join(".env"), at.join(".env")).expect("link");
    std::os::unix::fs::symlink(outside.path().join("out.db"), at.join("out.db")).expect("link");
    std::os::unix::fs::symlink(outside.path(), at.join("sub")).expect("link");
    sqlite(at, "dev.db", SMALL);
    assert_eq!(find(at).len(), 1);
    let up = format!(
        "../{}/out.db",
        outside.path().file_name().expect("name").to_string_lossy()
    );
    let absolute = outside.path().join("out.db").display().to_string();
    for source in [
        "out.db",
        "sub/out.db",
        ".env#DATABASE_URL",
        &up,
        &absolute,
        "",
    ] {
        let database = Database {
            source: source.into(),
            engine: Engine::Sqlite,
            name: "out.db".into(),
            host: None,
            port: None,
            is_here: true,
        };
        let told = answer(&Question::Tables {
            folder: at.display().to_string(),
            database,
        });
        assert_eq!(
            told,
            Answer::Refused {
                refusal: Refusal::Gone
            },
            "{source}"
        );
    }
}

#[test]
fn spec_database_011_nessas_own_data() {
    let folder = tempfile::tempdir().expect("folder");
    let at = folder.path();
    let kept = at.join("before#2/dot-nessa");
    for below in ["auth", "conversations", "workspaces/default"] {
        fs::create_dir_all(kept.join(below)).expect("folder");
    }
    sqlite(&kept, "bookmarks.sqlite3", SMALL);
    sqlite(&kept, "auth/secrets.sqlite3", SMALL);
    sqlite(&kept, "conversations/issues.sqlite3", SMALL);
    sqlite(&kept, "workspaces/default/shop.db", SMALL);
    put(&kept, ".env", "DATABASE_URL=postgres://localhost/kept");
    for other in ["app/auth", "app/conversations", "only/auth"] {
        fs::create_dir_all(at.join(other)).expect("folder");
    }
    sqlite(at, "app/auth/users.db", SMALL);
    sqlite(at, "app/conversations/chats.db", SMALL);
    sqlite(at, "only/auth/secrets.sqlite3", SMALL);
    assert_eq!(
        found(at),
        (
            vec![
                "users.db".into(),
                "chats.db".into(),
                "secrets.sqlite3".into()
            ],
            false
        )
    );
    assert_eq!(found(&kept), (vec![], false));
    let workspace = kept.join("workspaces/default");
    assert_eq!(found(&workspace), (vec!["shop.db".into()], false));

    let gone = |folder: &Path, source: &str| {
        let mut database = find(at).remove(0);
        database.source = source.into();
        let told = answer(&Question::Tables {
            folder: folder.display().to_string(),
            database,
        });
        let refusal = Refusal::Gone;
        assert_eq!(told, Answer::Refused { refusal }, "{source}");
    };
    for source in [
        "bookmarks.sqlite3",
        "auth/secrets.sqlite3",
        ".env#DATABASE_URL",
    ] {
        gone(at, &format!("before#2/dot-nessa/{source}"));
        gone(&kept, source);
    }
}

#[test]
fn spec_database_001_bad_files_left_out() {
    let folder = tempfile::tempdir().expect("folder");
    let at = folder.path();
    put(
        at,
        ".env",
        &format!(
            "DATABASE_URL=postgres://localhost/a\n{}",
            "#".repeat(70_000)
        ),
    );
    fs::write(at.join(".env.bad"), [0xff, 0xfe]).expect("written");
    put(at, ".env.local", "DATABASE_URL=postgres://localhost/b");
    assert_eq!(find(at).len(), 1);
    let much = format!("A=postgres://localhost/{}", "x".repeat(60_000));
    put(
        at,
        ".env.much",
        &format!("{much}\nB=postgres://localhost/c"),
    );
    let (names, has_more) = found(at);
    assert_eq!((names, has_more), (vec!["b".into(), "c".into()], true));
    assert_eq!(find(&at.join("nowhere")), []);
}

#[test]
fn spec_database_001_too_many_names() {
    let folder = tempfile::tempdir().expect("folder");
    let at = folder.path();
    put(at, "z/.env", "DATABASE_URL=postgres://localhost/z");
    put(at, "a/0", "");
    for number in 1..19_990 {
        fs::hard_link(at.join("a/0"), at.join(format!("a/{number}"))).expect("linked");
    }
    assert_eq!(found(at), (vec!["z".into()], false));
    for number in 0..20 {
        put(at, &format!("b/{number}"), "");
    }
    assert_eq!(found(at), (vec![], true));
}

#[test]
fn a_folder_may_have_any_sign_in_its_name() {
    let folder = tempfile::tempdir().expect("folder");
    let at = folder.path();
    put(at, "c#app/.env", "DATABASE_URL=postgres://127.0.0.1:1/shop");
    let told = answer(&Question::Tables {
        folder: at.display().to_string(),
        database: find(at).remove(0),
    });
    let refusal = Refusal::Unreachable;
    assert_eq!(told, Answer::Refused { refusal });
}

#[test]
fn an_address_that_names_no_database_is_left_out() {
    let folder = tempfile::tempdir().expect("folder");
    put(
        folder.path(),
        ".env",
        "A=postgres://ada@localhost\nB=postgres://bob@localhost\nC=postgres://bob@localhost/shop",
    );
    let names: Vec<_> = find(folder.path())
        .into_iter()
        .map(|one| one.name)
        .collect();
    assert_eq!(names, ["shop"]);
}

#[test]
fn spec_database_005_too_deep_to_be_listed() {
    let folder = tempfile::tempdir().expect("folder");
    let at = folder.path();
    put(
        at,
        "a/b/c/.env",
        "DATABASE_URL=postgres://localhost:5432/shop",
    );
    let mut database = find(at).remove(0);
    put(
        at,
        "a/b/c/d/.env",
        "DATABASE_URL=postgres://localhost:5432/shop",
    );
    assert_eq!(find(at).len(), 1);
    database.source = "a/b/c/d/.env#DATABASE_URL".into();
    assert_eq!(
        answer(&Question::Tables {
            folder: at.display().to_string(),
            database,
        }),
        Answer::Refused {
            refusal: Refusal::Gone
        }
    );
}

#[test]
fn spec_database_005_another_database_now() {
    let folder = tempfile::tempdir().expect("folder");
    let at = folder.path();
    put(at, ".env", "DATABASE_URL=postgres://localhost:5432/shop");
    let database = find(at).remove(0);
    let ask = || {
        answer(&Question::Tables {
            folder: at.display().to_string(),
            database: database.clone(),
        })
    };
    put(at, ".env", "DATABASE_URL=postgres://localhost:5433/shop");
    assert_eq!(
        ask(),
        Answer::Refused {
            refusal: Refusal::AnotherNow
        }
    );
    put(
        at,
        ".env",
        "DATABASE_URL=postgres://db.example.com:5432/shop",
    );
    assert_eq!(
        ask(),
        Answer::Refused {
            refusal: Refusal::Elsewhere
        }
    );
    fs::remove_file(at.join(".env")).expect("gone");
    assert_eq!(
        ask(),
        Answer::Refused {
            refusal: Refusal::Gone
        }
    );
}

#[test]
fn nobody_there_is_said_without_the_address() {
    let folder = tempfile::tempdir().expect("folder");
    let at = folder.path();
    let port = std::net::TcpListener::bind("127.0.0.1:0")
        .and_then(|one| one.local_addr())
        .expect("a port")
        .port();
    put(
        at,
        ".env",
        &format!("DATABASE_URL=postgres://ada:hunter2@localhost:{port}/shop"),
    );
    let told = answer(&Question::Tables {
        folder: at.display().to_string(),
        database: find(at).remove(0),
    });
    assert_eq!(
        told,
        Answer::Refused {
            refusal: Refusal::Unreachable
        }
    );
}

#[test]
fn one_that_hangs_up_did_not_refuse_the_sign_in() {
    let server = std::net::TcpListener::bind("127.0.0.1:0").expect("a port");
    let port = server.local_addr().expect("a port").port();
    std::thread::spawn(move || {
        for caller in server.incoming().flatten() {
            let _ = std::io::Read::read(&mut &caller, &mut [0; 256]);
        }
    });
    let folder = tempfile::tempdir().expect("folder");
    let at = folder.path();
    let url = format!("DATABASE_URL=postgres://ada@127.0.0.1:{port}/shop");
    put(at, ".env", &url);
    let told = answer(&Question::Tables {
        folder: at.display().to_string(),
        database: find(at).remove(0),
    });
    let refusal = Refusal::Unreachable;
    assert_eq!(told, Answer::Refused { refusal });
}

#[test]
fn a_large_blob_does_not_stop_a_filter() {
    let place = Place::sqlite(
        "CREATE TABLE t (a integer PRIMARY KEY, raw blob);
         INSERT INTO t VALUES (1, zeroblob(40000000)), (2, x'41');",
    );
    let found = first(place.filtered("raw", Test::Is, Some("41")));
    assert_eq!(found, ["2"]);
}

#[test]
fn spec_database_002_sqlite_writes() {
    let place = Place::sqlite(SMALL);
    let other = place.folder.path().join("other.db");
    let attach = format!("ATTACH '{}' AS o", other.display());
    let vacuum = format!("VACUUM INTO '{}'", other.display());
    for sql in [
        "DELETE FROM t",
        "INSERT INTO t VALUES (3, 'y') RETURNING id",
        "WITH d AS (SELECT 1) DELETE FROM t",
        "CREATE TABLE u (id)",
        "DROP TABLE t",
        "PRAGMA journal_mode = WAL",
        "PRAGMA writable_schema = 1",
        "BEGIN IMMEDIATE",
        "SELECT load_extension('x')",
        "SELECT 1; DELETE FROM t",
        "SELECT 1); DELETE FROM t; --",
        &attach,
        &vacuum,
    ] {
        message(place.sql(sql));
    }
    assert!(!other.exists());
    assert_eq!(first(place.sql("SELECT count(*) FROM t")), ["2"]);
}

#[test]
fn spec_database_002_postgres_writes() {
    let Some(place) = Place::postgres(
        "writes",
        &format!(
            "{SMALL} CREATE SEQUENCE s; CREATE FUNCTION w() RETURNS int LANGUAGE plpgsql AS
             $$ BEGIN INSERT INTO t VALUES (9, 'w'); RETURN 1; END $$;"
        ),
    ) else {
        return;
    };
    for sql in [
        "DELETE FROM t",
        "DELETE FROM t RETURNING id",
        "WITH d AS (DELETE FROM t RETURNING id) SELECT * FROM d",
        "SELECT w()",
        "SELECT nextval('s')",
        "SELECT lo_create(0)",
        "SELECT set_config('transaction_read_only', 'off', false)",
        "SELECT 1; DELETE FROM t",
        "SELECT 1) AS r; COMMIT; INSERT INTO t VALUES (100, 'x'); --",
        "SELECT 1) AS r; COMMIT; DELETE FROM t; SELECT * FROM (SELECT 1",
        "COPY t TO PROGRAM 'cat'",
        "CREATE TABLE u (id int)",
    ] {
        message(place.sql(sql));
    }
    assert_eq!(first(place.sql("SELECT count(*) FROM t")), ["2"]);
}

fn many(kind: &str) -> String {
    format!(
        "CREATE TABLE t (id integer PRIMARY KEY, a integer);
         INSERT INTO t {kind};"
    )
}

fn parts_fit(place: &Place) {
    let mut seen = Vec::new();
    loop {
        let part = rows(place.ask(whole(Some(("a", Sort::Down))), seen.len()));
        assert!(part.can_go_on);
        assert!(part.rows.len() <= 200);
        seen.extend(part.rows.into_iter().map(|row| row[0].text.clone()));
        if !part.has_more {
            break;
        }
    }
    assert_eq!(seen.len(), 500);
    seen.sort();
    seen.dedup();
    assert_eq!(seen.len(), 500);
}

const COUNTED: &str = "SELECT i, i % 3 FROM (WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 500) SELECT i FROM n) AS n";

#[test]
fn spec_database_004_equal_values_in_parts() {
    parts_fit(&Place::sqlite(&many(COUNTED)));
    if let Some(place) = Place::postgres("parts", &many(COUNTED)) {
        parts_fit(&place);
    }
}

fn wide_and_cut(place: &Place) {
    let part = rows(place.ask(whole(None), 0));
    let told = serde_json::to_string(&part).expect("json").len();
    assert!(part.has_more && part.can_go_on);
    assert!(
        !part.rows.is_empty() && part.rows.len() < 200,
        "{}",
        part.rows.len()
    );
    assert!(told <= MAX_ANSWER_BYTES, "{told}");
    assert!(part.rows[0][1].is_cut);
    assert_eq!(
        part.rows[0][1]
            .text
            .as_ref()
            .map(|text| text.chars().count()),
        Some(2_000)
    );
    let next = rows(place.ask(whole(None), part.rows.len()));
    assert_eq!(
        next.rows[0][0].text,
        Some((part.rows.len() + 1).to_string())
    );
    let typed = rows(place.sql("SELECT a, NULL, 'é' FROM t WHERE id = 1"));
    assert!(typed.rows[0][0].is_cut && !typed.can_go_on);
    assert_eq!(typed.rows[0][1].text, None);
    assert!(!typed.rows[0][1].is_cut);
    assert_eq!(typed.rows[0][2].text.as_deref(), Some("é"));
}

#[test]
fn spec_database_004_wide_rows_cut_and_null() {
    let columns: String = (0..5).map(|at| format!(", c{at} text")).collect();
    let made = |text: &str| {
        let copies = format!(", {text}").repeat(5);
        format!(
            "CREATE TABLE t (id integer PRIMARY KEY, a text{columns});
             INSERT INTO t SELECT i, {text}{copies} FROM ({COUNTED}) AS m;"
        )
    };
    wide_and_cut(&Place::sqlite(&made(
        "replace(hex(zeroblob(2500)), '00', '\"é')",
    )));
    if let Some(place) = Place::postgres("wide", &made("repeat('\"é', 2500)")) {
        wide_and_cut(&place);
    }
}

#[test]
fn spec_database_004_sql_that_leaves_no_room() {
    let place = Place::sqlite("CREATE TABLE t (id integer)");
    let mut said = Vec::new();
    for letters in (6_000..=10_000).step_by(97) {
        let told = place.sql(&format!("SELECT '{}' AS x", "\u{1}".repeat(letters)));
        let size = serde_json::to_string(&told).expect("json").len();
        assert!(size <= MAX_ANSWER_BYTES, "{letters}: {size}");
        said.push(match told {
            Answer::Rows { rows } => rows.rows[0][0].text.is_some(),
            told => !message(told).contains("no room"),
        });
    }
    assert!(said[0] && !said[said.len() - 1]);
}

#[test]
fn spec_database_004_one_row_too_large() {
    let columns: String = (0..60).map(|at| format!(", c{at} text")).collect();
    let values = ", replace(hex(zeroblob(2500)), '00', '\"é')".repeat(60);
    let place = Place::sqlite(&format!(
        "CREATE TABLE t (id integer PRIMARY KEY{columns});
         INSERT INTO t SELECT i {values} FROM (SELECT 1 AS i UNION SELECT 2) AS n;"
    ));
    let part = rows(place.ask(whole(None), 0));
    let told = serde_json::to_string(&part).expect("json").len();
    assert!(told <= MAX_ANSWER_BYTES, "{told}");
    assert_eq!(part.rows.len(), 1);
    assert!(part.has_more && part.rows[0][60].is_cut);
    assert!(part.rows[0][60]
        .text
        .as_ref()
        .is_some_and(|text| text.len() > 100));
    assert_eq!(
        rows(place.ask(whole(None), 1)).rows[0][0].text.as_deref(),
        Some("2")
    );
}

#[test]
fn spec_database_004_too_many_tables() {
    let made: String = (0..1_100)
        .map(|at| format!("CREATE TABLE \"{at:04}{}\" (id);", "n".repeat(at % 60)))
        .collect();
    let place = Place::sqlite(&made);
    let told = answer(&Question::Tables {
        folder: place.folder.path().display().to_string(),
        database: place.database.clone(),
    });
    let size = serde_json::to_string(&told).expect("json").len();
    assert!(size <= MAX_ANSWER_BYTES, "{size}");
    let Answer::Tables { tables } = told else {
        panic!("tables");
    };
    assert!(tables.has_more && tables.tables.len() > 500);
}

#[test]
fn spec_database_004_ends_by_itself() {
    let silent = std::net::TcpListener::bind("127.0.0.1:0").expect("a port");
    let port = silent.local_addr().expect("a port").port();
    let folder = tempfile::tempdir().expect("folder");
    let url = format!("DATABASE_URL=postgres://localhost:{port}/shop");
    put(folder.path(), ".env", &url);
    let program = |question: Option<&Question>| {
        let mut program = std::process::Command::new(env!("CARGO_BIN_EXE_nessa-read-database"));
        program.env_clear();
        if let Some(question) = question {
            let question = serde_json::to_string(question).expect("json");
            program.env(QUESTION_VARIABLE, question);
        }
        program.output().expect("it runs")
    };
    let found = program(Some(&Question::Find {
        folder: folder.path().display().to_string(),
    }));
    assert!(found.status.success());
    let Answer::Found {
        found: Found { databases, .. },
    } = serde_json::from_slice(&found.stdout).expect("json")
    else {
        panic!("found");
    };
    let unasked: Answer = serde_json::from_slice(&program(None).stdout).expect("json");
    let not_understood = Refusal::NotUnderstood;
    assert_eq!(
        unasked,
        Answer::Refused {
            refusal: not_understood
        }
    );
    let started = std::time::Instant::now();
    let ended = program(Some(&Question::Tables {
        folder: folder.path().display().to_string(),
        database: databases[0].clone(),
    }));
    assert!(!ended.status.success() && ended.stdout.is_empty());
    assert!(started.elapsed() < MOST_FOR_THE_PROGRAM + Duration::from_secs(5));
}

#[test]
fn spec_database_004_too_slow() {
    let endless =
        "WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 0 FROM n) SELECT count(*) FROM n";
    let slow = Answer::Refused {
        refusal: Refusal::TooSlow,
    };
    assert_eq!(Place::sqlite(SMALL).sql(endless), slow);
    if let Some(place) = Place::postgres("slow", SMALL) {
        assert_eq!(place.sql("SELECT pg_sleep(20)"), slow);
    }
}

#[test]
fn spec_database_007_sqlite_kinds() {
    let place = Place::sqlite(
        "CREATE TABLE t (name text, plain, number integer, price real, at text, body blob);
         INSERT INTO t VALUES ('O''Brien\\', 5, 5, 1.5, '2026-12-30', x'00ff'),
                              ('Ada', 'five', 12, 2.0, '2027-01-02', NULL);",
    );
    for (column, test, value, wanted) in [
        ("name", Test::Is, Some("O'Brien\\"), "O'Brien\\"),
        ("name", Test::Contains, Some("BRI"), "O'Brien\\"),
        ("name", Test::IsNot, Some("Ada"), "O'Brien\\"),
        ("plain", Test::Is, Some("5"), "O'Brien\\"),
        ("number", Test::Is, Some("5"), "O'Brien\\"),
        ("number", Test::Less, Some("12"), "O'Brien\\"),
        ("price", Test::Is, Some("2.0"), "Ada"),
        ("price", Test::More, Some("1.5"), "Ada"),
        ("at", Test::More, Some("2026-12-31"), "Ada"),
        ("body", Test::Null, None, "Ada"),
        ("body", Test::NotNull, None, "O'Brien\\"),
    ] {
        let found = first(place.filtered(column, test, value));
        assert_eq!(found, [wanted], "{column} {test:?} {value:?}");
    }
}

#[test]
fn spec_database_007_postgres_kinds() {
    let Some(place) = Place::postgres(
        "kinds",
        "CREATE TABLE t (name text, number integer, price numeric, at date, yes boolean, body json, list text[]);
         INSERT INTO t VALUES ('O''Brien\\', 5, 1.50, '2026-12-30', true, '{\"a\": 1}', '{a,b}'),
                              ('Ada', 12, 2, '2027-01-02', false, NULL, NULL);
         ALTER ROLE CURRENT_USER IN DATABASE CURRENT_DATABASE_NAME SET standard_conforming_strings = off;"
            .replace(
                "ALTER ROLE CURRENT_USER IN DATABASE CURRENT_DATABASE_NAME",
                &format!("ALTER DATABASE nessa_reads_kinds_{}", std::process::id()),
            )
            .as_str(),
    ) else {
        return;
    };
    for (column, test, value, wanted) in [
        ("name", Test::Is, Some("O'Brien\\"), "O'Brien\\"),
        ("name", Test::Contains, Some("BRI"), "O'Brien\\"),
        ("name", Test::IsNot, Some("Ada"), "O'Brien\\"),
        ("number", Test::Is, Some("5"), "O'Brien\\"),
        ("number", Test::Contains, Some("2"), "Ada"),
        ("number", Test::Less, Some("12"), "O'Brien\\"),
        ("price", Test::Is, Some("1.50"), "O'Brien\\"),
        ("price", Test::More, Some("1.5"), "Ada"),
        ("at", Test::More, Some("2026-12-31"), "Ada"),
        ("yes", Test::Is, Some("true"), "O'Brien\\"),
        ("body", Test::Is, Some("{\"a\": 1}"), "O'Brien\\"),
        ("list", Test::Contains, Some("b"), "O'Brien\\"),
        ("body", Test::Null, None, "Ada"),
        ("body", Test::NotNull, None, "O'Brien\\"),
    ] {
        let found = first(place.filtered(column, test, value));
        assert_eq!(found, [wanted], "{column} {test:?} {value:?}");
    }
    message(place.filtered("number", Test::More, Some("many")));
}

#[test]
fn spec_database_007_missing_column() {
    let lite = Place::sqlite(SMALL);
    let mut places = vec![lite];
    places.extend(Place::postgres("missing", SMALL));
    for place in &places {
        message(place.filtered("gone", Test::Is, Some("gone")));
        message(place.ask(whole(Some(("gone", Sort::Up))), 0));
        message(place.sql("SELECT \"gone\" FROM t"));
        let gone = Asked::Table {
            schema: None,
            table: "gone".into(),
            filters: Vec::new(),
            order: None,
        };
        let told = place.ask(gone, 0);
        assert_eq!(
            told,
            Answer::Refused {
                refusal: Refusal::NoTable
            }
        );
    }
}

#[test]
fn tables_say_their_keys_and_what_they_point_to() {
    let sql = "CREATE TABLE a (id integer PRIMARY KEY, name text);
               CREATE TABLE b (id integer PRIMARY KEY, a_id integer REFERENCES a, n text);
               CREATE VIEW c AS SELECT id FROM a;";
    let mut places = vec![Place::sqlite(sql)];
    places.extend(Place::postgres("tables", sql));
    for place in &places {
        let tables = place.tables();
        let names: Vec<_> = tables.iter().map(|table| table.name.as_str()).collect();
        assert_eq!(names, ["a", "b", "c"]);
        let columns = rows(place.ask(asked("b"), 0)).columns;
        assert!(columns[0].is_key && !columns[1].is_key);
        assert_eq!(columns[1].kind.as_deref(), Some("integer"));
        let to = columns[1].points_to.as_ref().expect("points");
        assert_eq!((to.table.as_str(), to.column.as_str()), ("a", "id"));
        assert_eq!(columns[2].points_to, None);
    }
}

#[test]
fn a_question_and_an_answer_survive_the_way() {
    let place = Place::sqlite(SMALL);
    let question = Question::Rows {
        folder: "/f".into(),
        database: place.database.clone(),
        asked: whole(Some(("id", Sort::Down))),
        from: 200,
    };
    let sent = serde_json::to_string(&question).expect("json");
    assert_eq!(
        serde_json::from_str::<Question>(&sent).expect("read"),
        question
    );
    for told in [
        place.ask(whole(None), 0),
        place.sql("SELEC"),
        Answer::Refused {
            refusal: Refusal::Gone,
        },
    ] {
        let sent = serde_json::to_string(&told).expect("json");
        assert_eq!(serde_json::from_str::<Answer>(&sent).expect("read"), told);
    }
}

#[test]
fn spec_database_007_sqlite_goes_by_how_a_value_is_kept() {
    let place = Place::sqlite(
        "CREATE TABLE t (a integer PRIMARY KEY, made date, name text, any, raw blob);
         INSERT INTO t VALUES (1, '2023-05-01', '10', 7, x'414243'),
             (2, '2024-05-01', '9', 'x', NULL), (3, '2025-01-01', 'abc', 40, NULL);",
    );
    for (column, test, value, wanted) in [
        ("made", Test::Less, "2024", &["1"][..]),
        ("made", Test::More, "2024", &["2", "3"]),
        ("name", Test::More, "5", &["2", "3"]),
        ("any", Test::More, "8", &["2", "3"]),
        ("any", Test::Less, "8", &["1"]),
        ("a", Test::More, "2", &["3"]),
        ("raw", Test::Is, "414243", &["1"]),
        ("raw", Test::Contains, "4142", &["1"]),
        ("raw", Test::Is, "ABC", &[]),
    ] {
        let found = first(place.filtered(column, test, Some(value)));
        assert_eq!(found, wanted, "{column} {test:?} {value}");
    }
}

#[test]
fn spec_database_004_much_work_in_few_steps() {
    let place = Place::sqlite(SMALL);
    let started = std::time::Instant::now();
    let heavy = "WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 40)
         SELECT i, randomblob(30000000) AS b FROM n ORDER BY b";
    let told = place.sql(heavy);
    assert!(matches!(told, Answer::Refused { .. }), "{told:?}");
    assert!(started.elapsed() < Duration::from_secs(8));
}

#[test]
fn a_name_that_is_too_long_is_cut_or_left_out() {
    let long = "x".repeat(1_100);
    let place = Place::sqlite(&format!(
        "CREATE TABLE {long} (id); CREATE TABLE t (id); CREATE TABLE u ({long} text);
         INSERT INTO t VALUES (1);"
    ));
    let names: Vec<_> = place.tables().into_iter().map(|one| one.name).collect();
    assert_eq!(names, ["t", "u"]);
    let told = rows(place.sql(&format!("SELECT '{long}'")));
    assert_eq!(told.columns[0].name.chars().count(), 1_024);
    assert!(message(place.ask(asked("u"), 0)).contains("too long"));
}

#[test]
fn a_link_names_the_table_as_it_is_kept() {
    let place = Place::sqlite(
        "CREATE TABLE customers (id integer PRIMARY KEY);
         CREATE TABLE t (id integer PRIMARY KEY, who REFERENCES Customers(id));",
    );
    let columns = rows(place.ask(whole(None), 0)).columns;
    let to = columns[1].points_to.as_ref().expect("a link");
    assert_eq!(to.table, "customers");
    assert!(rows(place.ask(asked("CUSTOMERS"), 0)).rows.is_empty());
}

#[test]
fn a_table_for_searching_words_can_be_read() {
    let place = Place::sqlite(
        "CREATE VIRTUAL TABLE t USING fts5(words); INSERT INTO t VALUES ('one two');",
    );
    assert_eq!(first(place.ask(whole(None), 0)), ["one two"]);
}

#[test]
fn a_server_s_own_answer_is_not_lost_to_another_host() {
    let Some(place) = Place::postgres("hosts", "CREATE TABLE none ()") else {
        return;
    };
    assert!(message(place.ask(asked("none"), 0)).contains("no columns"));
    let port = place.database.port.expect("a port");
    let folder = tempfile::tempdir().expect("folder");
    let at = folder.path();
    let url = std::env::var("NESSA_POSTGRES_URL").expect("a server");
    let (_, rest) = url.split_once("://").expect("an address");
    let (person, _) = rest.rsplit_once('@').expect("a person");
    for (person, name, refusal) in [
        ("nobody_like_that:x", "postgres", Refusal::SignIn),
        (person, "nothing_like_that", Refusal::Gone),
    ] {
        put(
            at,
            ".env",
            &format!("DATABASE_URL=postgres://{person}@localhost:{port}/{name}"),
        );
        let told = answer(&Question::Tables {
            folder: at.display().to_string(),
            database: find(at).remove(0),
        });
        assert_eq!(told, Answer::Refused { refusal });
    }
}
