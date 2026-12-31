use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use async_trait::async_trait;
use nessa_auth_ports::application::ports::Clock;
use nessa_contract_databases::methods::{
    DatabasesList, DatabasesListRows, DatabasesListTables, DatabasesSetBack,
};
use nessa_conversation::application::{ConversationError, DatabaseOutcome};
use nessa_conversation::domain::{ChatDatabase, ChatDatabases, MissingDatabase};
use nessa_conversation_core::ConversationId;
use nessa_databases::answer;
use nessa_databases_talk::{
    Answer, Question, MAX_CELL_CHARS, MAX_FILTERS, MAX_NAME_CHARS, MAX_SOURCE_CHARS, MAX_SQL_BYTES,
    MOST_COLUMNS, MOST_DATABASES, MOST_TABLES, ROWS_IN_A_PART,
};
use nessa_gateway_databases::agent_tools::{AgentAsk, AgentTurn};
use nessa_gateway_databases::infrastructure::RecordFiles;
use nessa_gateway_databases::reading::{Asking, Entry, NotKept, Reading, Record, Who};
use nessa_gateway_databases::{CopiesOfChats, DatabasesArea};
use nessa_gateway_frame::testing::{ask, owner, person, Happened, Said};
use nessa_gateway_frame::Caller;
use nessa_gateway_readers::{FoldersOfChats, NoAnswer, NoFolder, Reader, Stop, MOST_READERS};
use nessa_product_values::Method;
use serde_json::{json, Value};
use tokio::sync::{watch, Notify};

const HERS: &str = "00000000-0000-4000-8000-000000000001";
const AWAY: &str = "00000000-0000-4000-8000-000000000002";
const HIS: &str = "00000000-0000-4000-8000-000000000003";
const VIEW: &str = "00000000-0000-4000-8000-00000000000a";
const ANOTHER_VIEW: &str = "00000000-0000-4000-8000-00000000000b";

struct HerChats {
    folder: PathBuf,
    is_slow: AtomicBool,
    goes_on: Notify,
    own: Mutex<Option<ChatDatabases>>,
    ends: Mutex<Option<Result<DatabaseOutcome, ConversationError>>>,
    set_back: Mutex<Vec<(String, bool)>>,
    is_unreadable: AtomicBool,
}

#[async_trait]
impl CopiesOfChats for HerChats {
    async fn copies(
        &self,
        _: &Caller,
        _: &ConversationId,
    ) -> Result<Option<ChatDatabases>, ConversationError> {
        match self.is_unreadable.load(Ordering::SeqCst) {
            true => Err(ConversationError::PlacementUnreadable),
            false => Ok(self.own.lock().unwrap().clone()),
        }
    }

    async fn set_back(
        &self,
        caller: &Caller,
        chat: &ConversationId,
        asked: (String, bool),
        _: String,
    ) -> Result<DatabaseOutcome, ConversationError> {
        if (caller.principal().as_str(), chat.to_string().as_str()) != ("ada", HERS) {
            return Err(ConversationError::NotFound);
        }
        self.set_back.lock().unwrap().push(asked);
        let ends = self.ends.lock().unwrap().take();
        ends.unwrap_or(Ok(DatabaseOutcome::Done))
    }
}

#[async_trait]
impl FoldersOfChats for HerChats {
    async fn folder_for_terminals(
        &self,
        caller: &Caller,
        _: &str,
        chat: &ConversationId,
    ) -> Result<PathBuf, NoFolder> {
        match (caller.principal().as_str(), chat.to_string().as_str()) {
            ("ada", HERS) => {
                if self.is_slow.swap(false, Ordering::SeqCst) {
                    self.goes_on.notified().await;
                }
                Ok(self.folder.clone())
            }
            ("ada", AWAY) => Err(NoFolder::ChatIsElsewhere),
            _ => Err(NoFolder::NoSuchChat),
        }
    }
}

#[derive(Default)]
struct InThisProgram {
    reads: AtomicUsize,
    holds: AtomicBool,
    goes_on: Notify,
}

#[async_trait]
impl Reader<Question, Answer> for InThisProgram {
    async fn read(&self, question: &Question, mut stop: Stop) -> Result<Answer, NoAnswer> {
        if *stop.borrow() {
            return Err(NoAnswer::Stopped);
        }
        self.reads.fetch_add(1, Ordering::SeqCst);
        if self.holds.load(Ordering::SeqCst) {
            let stopped = async { stop.wait_for(|stop| *stop).await.is_ok() };
            tokio::select! {
                true = stopped => return Err(NoAnswer::Stopped),
                () = self.goes_on.notified() => {}
            }
        }
        let question = question.clone();
        let answered = tokio::task::spawn_blocking(move || answer(&question)).await;
        answered.map_err(|_| NoAnswer::Broken)
    }
}

struct Noon;

impl Clock for Noon {
    fn unix_milliseconds(&self) -> u64 {
        1_798_632_000_000
    }
}

struct FailsAfter(Arc<dyn Record>, AtomicUsize);

#[async_trait]
impl Record for FailsAfter {
    async fn keep(&self, entry: &Entry) -> Result<(), NotKept> {
        let left = self.1.load(Ordering::SeqCst);
        if left == 0 {
            return Err(NotKept);
        }
        self.1.store(left - 1, Ordering::SeqCst);
        self.0.keep(entry).await
    }
}

struct Desk {
    folder: tempfile::TempDir,
    reader: Arc<InThisProgram>,
    reading: Arc<Reading>,
    area: Arc<DatabasesArea>,
    chats: Arc<HerChats>,
}

fn desk_that_keeps(most: usize) -> Desk {
    let folder = tempfile::tempdir().expect("folder");
    let project = folder.path().join("project");
    std::fs::create_dir(&project).expect("folder");
    std::fs::write(
        project.join(".env"),
        "LIVE=postgres://ada:hunter2@db.example.com/shop",
    )
    .expect("written");
    rusqlite::Connection::open(project.join("dev.db"))
        .and_then(|made| {
            made.execute_batch(
                "CREATE TABLE t (id integer PRIMARY KEY, a text);
                 INSERT INTO t VALUES (1, 'secret-value'), (2, NULL);",
            )
        })
        .expect("made");
    let files = RecordFiles::new(folder.path().join("audit"), Arc::new(Noon));
    let record = FailsAfter(Arc::new(files), AtomicUsize::new(most));
    let reader = Arc::new(InThisProgram::default());
    let reading = Reading::new(reader.clone(), Arc::new(record));
    let chats = Arc::new(HerChats {
        folder: project,
        is_slow: AtomicBool::default(),
        goes_on: Notify::new(),
        own: Mutex::default(),
        ends: Mutex::default(),
        set_back: Mutex::default(),
        is_unreadable: AtomicBool::default(),
    });
    Desk {
        area: DatabasesArea::new(Some(reading.clone()), chats.clone(), Some(chats.clone())),
        chats,
        folder,
        reader,
        reading,
    }
}

fn desk() -> Desk {
    desk_that_keeps(usize::MAX)
}

fn lite() -> Value {
    json!({"source": "dev.db", "engine": "sqlite", "name": "dev.db", "isHere": true})
}

fn rows_of(chat: &str, view: &str, more: Value) -> Value {
    let mut asked =
        json!({"sessionId": chat, "viewId": view, "number": 1, "database": lite(), "from": 0});
    let more = more.as_object().expect("an object").clone();
    asked.as_object_mut().expect("an object").extend(more);
    asked
}

fn code(said: Result<Value, Said>) -> &'static str {
    let (happened, code, _) = said.expect_err("refused");
    assert_eq!(happened, Happened::Nothing);
    code
}

impl Desk {
    async fn ask<M: Method>(&self, who: &str, params: Value) -> Result<Value, Said>
    where
        DatabasesArea: nessa_gateway_frame::Handle<M>,
    {
        ask::<M>(&*self.area, &owner(person(who, "acme")), params).await
    }

    fn records(&self) -> Vec<Value> {
        let Ok(files) = std::fs::read_dir(self.folder.path().join("audit")) else {
            return Vec::new();
        };
        let mut records: Vec<Value> = files
            .map(|file| std::fs::read(file.expect("file").path()).expect("read"))
            .map(|text| serde_json::from_slice(&text).expect("json"))
            .collect();
        records.sort_by_key(|one| one["progress"] != "asked");
        records
    }

    fn reads(&self) -> usize {
        self.reader.reads.load(Ordering::SeqCst)
    }

    async fn agent(&self, tool: &str, input: Value) -> Result<Value, String> {
        self.agent_in(Some(self.folder.path().join("project")), tool, input)
            .await
    }

    async fn agent_in(
        &self,
        folder: Option<PathBuf>,
        tool: &str,
        input: Value,
    ) -> Result<Value, String> {
        let (_going, stop) = watch::channel(false);
        let asking = Asking {
            request: "call-1".into(),
            who: Who::Agent {
                turn: "turn-1".into(),
            },
            chat: ConversationId::new(HERS).expect("a chat"),
        };
        let turn = AgentTurn {
            asking,
            folder,
            stop,
        };
        AgentAsk::read(tool, input)?.done(&self.reading, turn).await
    }
}

#[tokio::test]
async fn spec_database_005_person_in_a_project() {
    let desk = desk();
    let found = desk.ask::<DatabasesList>("ada", json!({"sessionId": HERS}));
    let found = found.await.expect("found")["items"].clone();
    assert_eq!(found[1], lite());
    assert_eq!(found[0]["isHere"], false);
    assert_eq!(found[0]["host"], "db.example.com");
    let asked = json!({"sessionId": HERS, "viewId": VIEW, "number": 1, "database": lite()});
    let tables = desk.ask::<DatabasesListTables>("ada", asked).await;
    assert_eq!(
        tables.expect("tables"),
        json!({"items": [{"name": "t"}], "hasMore": false})
    );
    let asked = rows_of(
        HERS,
        VIEW,
        json!({"table": {"name": "t"}, "order": {"column": "id", "isDown": true}}),
    );
    let rows = desk.ask::<DatabasesListRows>("ada", asked).await;
    assert_eq!(
        rows.expect("rows"),
        json!({
            "columns": [
                {"name": "id", "kind": "integer", "isKey": true},
                {"name": "a", "kind": "text", "isKey": false},
            ],
            "items": [[{"text": "2"}, {}], [{"text": "1"}, {"text": "secret-value"}]],
            "hasMore": false,
            "canGoOn": true,
            "sql": "SELECT * FROM \"t\"\nORDER BY \"id\" DESC",
        })
    );
}

#[tokio::test]
async fn spec_database_005_another_chat_refused_and_elsewhere_refused() {
    let desk = desk();
    for (who, chat, wanted) in [
        ("bob", HERS, "session_not_found"),
        ("ada", HIS, "session_not_found"),
        ("ada", AWAY, "session_works_elsewhere"),
    ] {
        let found = desk.ask::<DatabasesList>(who, json!({"sessionId": chat}));
        assert_eq!(code(found.await), wanted);
        let rows = rows_of(chat, VIEW, json!({"sql": "SELECT 1"}));
        assert_eq!(code(desk.ask::<DatabasesListRows>(who, rows).await), wanted);
    }
    assert_eq!(desk.reads(), 0);
    let refused: Vec<_> = desk
        .records()
        .iter()
        .map(|one| one["progress"].clone())
        .collect();
    assert_eq!(refused, ["refused", "refused", "refused"]);

    let live = json!({"source": ".env#LIVE", "engine": "postgres", "name": "shop", "host": "db.example.com", "port": 5432, "isHere": false});
    for is_here in [true, false] {
        let mut live = live.clone();
        live["isHere"] = json!(is_here);
        let asked = json!({"sessionId": HERS, "viewId": VIEW, "number": 1, "database": live});
        let told = desk.ask::<DatabasesListTables>("ada", asked).await;
        assert_eq!(code(told), "database_elsewhere");
    }
}

#[tokio::test]
async fn spec_database_005_visitor_refused() {
    let desk = desk();
    let list = json!({"sessionId": HERS});
    let tables = json!({"sessionId": HERS, "viewId": VIEW, "number": 1, "database": lite()});
    let rows = rows_of(HERS, VIEW, json!({"table": {"name": "t"}}));
    let refused = [
        desk.ask::<DatabasesList>("ben", list).await,
        desk.ask::<DatabasesListTables>("ben", tables).await,
        desk.ask::<DatabasesListRows>("ben", rows).await,
    ];
    for told in refused {
        assert_eq!(code(told), "session_not_found");
    }
    assert_eq!(desk.reads(), 0);
}

fn area(file: &str) -> Value {
    let at = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../protocol/product/areas/databases")
        .join(file);
    serde_json::from_slice(&std::fs::read(at).expect("read")).expect("json")
}

#[test]
fn spec_database_005_plugin_refused() {
    let names = area("names.json");
    let methods = names["methods"].as_object().expect("methods");
    assert_eq!(methods.len(), 4);
    for (name, method) in methods {
        assert_eq!(method["right"], Value::Null, "{name}");
        assert_eq!(method["permission"], "terminals.manage", "{name}");
    }
}

#[test]
fn the_contract_holds_what_the_reader_gives() {
    let schema = area("schema.json");
    for (at, wanted) in [
        (
            "DatabasesListResult/properties/items/maxItems",
            MOST_DATABASES,
        ),
        (
            "DatabasesListTablesResult/properties/items/maxItems",
            MOST_TABLES,
        ),
        (
            "DatabasesListRowsResult/properties/items/maxItems",
            ROWS_IN_A_PART,
        ),
        (
            "DatabasesListRowsResult/properties/columns/maxItems",
            MOST_COLUMNS,
        ),
        (
            "DatabasesListRowsParams/properties/filters/maxItems",
            MAX_FILTERS,
        ),
        (
            "DatabasesListRowsParams/properties/sql/x-utf8MaxBytes",
            MAX_SQL_BYTES,
        ),
        ("DatabaseCell/properties/text/maxLength", MAX_CELL_CHARS),
        ("Database/properties/source/maxLength", MAX_SOURCE_CHARS),
        ("Database/properties/name/maxLength", MAX_NAME_CHARS),
        ("Database/properties/host/maxLength", MAX_NAME_CHARS),
        ("DatabaseTable/properties/name/maxLength", MAX_NAME_CHARS),
        ("DatabaseColumn/properties/name/maxLength", MAX_NAME_CHARS),
        ("DatabaseColumn/properties/kind/maxLength", MAX_NAME_CHARS),
        (
            "DatabaseColumnTarget/properties/table/maxLength",
            MAX_NAME_CHARS,
        ),
    ] {
        let said = schema.pointer(&format!("/$defs/{at}"));
        assert_eq!(said, Some(&json!(wanted)), "{at}");
    }
}

#[tokio::test]
async fn what_can_not_be_meant_is_invalid() {
    let desk = desk();
    let table = json!({"name": "t"});
    for more in [
        json!({}),
        json!({"table": table, "sql": "SELECT 1"}),
        json!({"sql": "SELECT 1", "from": 1}),
        json!({"sql": "SELECT 1", "filters": []}),
        json!({"table": table, "viewId": "x"}),
        json!({"table": table, "sessionId": "x"}),
        json!({"table": table, "filters": [{"column": "a", "test": "is"}]}),
        json!({"sql": " ; "}),
    ] {
        let asked = rows_of(HERS, VIEW, more.clone());
        let told = desk.ask::<DatabasesListRows>("ada", asked).await;
        assert_eq!(code(told), "invalid_request", "{more}");
    }
}

#[tokio::test]
async fn a_database_s_own_words_come_with_its_refusal() {
    let desk = desk();
    let asked = rows_of(HERS, VIEW, json!({"sql": "SELECT gone FROM t"}));
    let told = desk.ask::<DatabasesListRows>("ada", asked).await;
    let (_, code, details) = told.expect_err("refused");
    assert_eq!(code, "database_query_refused");
    assert_eq!(details, Some(json!({"message": "no such column: gone"})));
}

#[tokio::test]
async fn spec_database_006_on_record_and_nothing_secret_said() {
    let desk = desk();
    let found = desk.ask::<DatabasesList>("ada", json!({"sessionId": HERS}));
    let found = found.await.expect("found").to_string();
    let sql = json!({"sql": "SELECT a FROM t WHERE a = 'secret-value'"});
    let read = desk.ask::<DatabasesListRows>("ada", rows_of(HERS, VIEW, sql));
    read.await.expect("rows");
    let records = desk.records();
    let said: Vec<_> = records.iter().map(|one| &one["progress"]).collect();
    assert_eq!(said, ["asked", "done"]);
    for one in &records {
        assert_eq!(one["initiator"]["principalId"], "ada");
        assert_eq!(one["sessionId"], HERS);
        assert_eq!(one["database"]["source"], "dev.db");
        assert_eq!(one["about"], json!({"kind": "sql"}));
    }
    let gone = json!({"table": {"name": "gone"}});
    let read = desk.ask::<DatabasesListRows>("ada", rows_of(HERS, VIEW, gone));
    assert_eq!(code(read.await), "database_table_not_found");
    let records = desk.records();
    let refused = records.iter().find(|one| one["progress"] == "refused");
    let refused = refused.expect("on record");
    assert_eq!(refused["refusal"], "no_table");
    assert_eq!(refused["about"]["table"], "gone");
    let all = format!("{found}{}", json!(records));
    for secret in ["hunter2", "ada:", "secret-value"] {
        assert!(!all.contains(secret), "{secret}");
    }
}

#[tokio::test]
async fn spec_database_006_no_record_no_read() {
    let sql = || rows_of(HERS, VIEW, json!({"sql": "SELECT 1"}));
    let desk = desk_that_keeps(0);
    let told = desk.ask::<DatabasesListRows>("ada", sql()).await;
    assert_eq!(code(told), "unavailable");
    assert_eq!(desk.reads(), 0);
    let desk = desk_that_keeps(1);
    let told = desk.ask::<DatabasesListRows>("ada", sql()).await;
    assert_eq!(code(told), "unavailable");
}

async fn until(desk: &Desk, reads: usize) {
    let all = async {
        while desk.reads() < reads {
            tokio::task::yield_now().await;
        }
    };
    let all = tokio::time::timeout(Duration::from_secs(20), all).await;
    all.expect("they read");
}

#[tokio::test]
async fn spec_database_004_newer_ends_older() {
    let desk = desk();
    desk.reader.holds.store(true, Ordering::SeqCst);
    let asks = |view: &'static str, sql: &str, number: u64| {
        let more = json!({"sql": sql, "number": number});
        desk.ask::<DatabasesListRows>("ada", rows_of(HERS, view, more))
    };
    let newest = async {
        until(&desk, 2).await;
        let (second, third, ()) = tokio::join!(
            asks(VIEW, "SELECT 2", 2),
            asks(VIEW, "SELECT 3", 3),
            async {
                until(&desk, 3).await;
                desk.reader.goes_on.notify_waiters();
            }
        );
        assert_eq!(code(second), "database_question_replaced");
        third
    };
    let (first, other, third) = tokio::join!(
        asks(VIEW, "SELECT 1", 1),
        asks(ANOTHER_VIEW, "SELECT 9", 1),
        newest
    );
    assert_eq!(code(first), "database_question_replaced");
    let shown = |told: Result<Value, Said>| told.expect("rows")["items"][0][0]["text"].clone();
    assert_eq!(shown(third), "3");
    assert_eq!(shown(other), "9");
}

#[tokio::test]
async fn spec_database_004_older_that_comes_late_ends_nothing() {
    let desk = desk();
    desk.reader.holds.store(true, Ordering::SeqCst);
    desk.chats.is_slow.store(true, Ordering::SeqCst);
    let asks = |number: u64| {
        let more = json!({"sql": format!("SELECT {number}"), "number": number});
        desk.ask::<DatabasesListRows>("ada", rows_of(HERS, VIEW, more))
    };
    let first = async {
        let told = asks(1).await;
        desk.reader.goes_on.notify_waiters();
        told
    };
    let (first, second, ()) = tokio::join!(first, asks(2), async {
        until(&desk, 1).await;
        desk.chats.goes_on.notify_one();
    });
    assert_eq!(code(first), "database_question_replaced");
    assert_eq!(second.expect("rows")["items"][0][0]["text"], "2");
}

#[tokio::test]
async fn spec_database_004_too_many_at_once() {
    let desk = desk();
    desk.reader.holds.store(true, Ordering::SeqCst);
    let finds = || desk.ask::<DatabasesList>("ada", json!({"sessionId": HERS}));
    let one_more = async {
        until(&desk, MOST_READERS).await;
        let refused = finds().await;
        desk.reader.goes_on.notify_waiters();
        refused
    };
    let (a, b, c, d, e, refused) =
        tokio::join!(finds(), finds(), finds(), finds(), finds(), one_more);
    assert_eq!(code(refused), "databases_busy");
    assert!([a, b, c, d, e].iter().all(Result::is_ok));
    desk.reader.holds.store(false, Ordering::SeqCst);
    finds().await.expect("there is room again");
}

#[tokio::test]
async fn spec_database_005_agent_in_its_chat() {
    let desk = desk();
    let listed = desk.agent("list_databases", json!({})).await.expect("list");
    assert_eq!(listed["databases"][1]["database"], "dev.db");
    assert!(!listed.to_string().contains("hunter2"));
    let tables = desk.agent("list_tables", json!({})).await.expect("tables");
    assert_eq!(tables["tables"], json!([{"table": "t"}]));
    let rows = desk.agent("read_rows", json!({"table": "t"})).await;
    let rows = rows.expect("rows");
    assert_eq!(rows["rows"], json!([["1", "secret-value"], ["2", null]]));
    assert_eq!(
        rows["columns"][0],
        json!({"name": "id", "kind": "integer", "isKey": true})
    );
    let counted = desk.agent("read_rows", json!({"sql": "SELECT count(*) FROM t"}));
    assert_eq!(counted.await.expect("rows")["rows"], json!([["2"]]));
    let records = desk.records();
    assert!(records
        .iter()
        .all(|one| one["initiator"]
            == json!({"kind": "agent", "sessionId": HERS, "turnId": "turn-1"})));

    let refused = desk
        .agent("read_rows", json!({"sql": "DELETE FROM t"}))
        .await;
    assert!(refused
        .expect_err("refused")
        .starts_with("The database refused it"));
    let live = desk
        .agent("list_tables", json!({"database": ".env#LIVE"}))
        .await;
    assert!(live.expect_err("refused").contains("another computer"));
    let before = desk.records().len();
    let none = desk.agent("list_tables", json!({"database": "x"})).await;
    assert!(none.expect_err("refused").contains("dev.db"));
    let away = desk.agent_in(None, "list_databases", json!({})).await;
    assert!(away
        .expect_err("refused")
        .contains("no folder on this computer"));
    assert_eq!(desk.records().len(), before + 1);
    let away = desk.agent_in(None, "read_rows", json!({"table": "t"}));
    assert!(away.await.is_err());
    let records = desk.records();
    let kept = |why: &str| {
        let kept = records.iter().find(|one| one["refusal"] == why);
        kept.expect("on record")["database"].clone()
    };
    assert_eq!(
        (kept("chat_is_elsewhere"), kept("gone")),
        (Value::Null, Value::Null)
    );
    for unreadable in [
        json!({}),
        json!({"table": "t", "sql": "SELECT 1"}),
        json!({"sql": "SELECT 1", "from": 5}),
        json!({"tabel": "t"}),
    ] {
        assert!(desk.agent("read_rows", unreadable).await.is_err());
    }
}

#[tokio::test]
async fn an_agent_goes_on_where_a_part_ended() {
    let desk = desk();
    rusqlite::Connection::open(desk.folder.path().join("project/dev.db"))
        .and_then(|made| {
            made.execute_batch(
                "WITH RECURSIVE n(i) AS (SELECT 3 UNION ALL SELECT i + 1 FROM n WHERE i < 250)
                 INSERT INTO t SELECT i, 'x' FROM n",
            )
        })
        .expect("more");
    let first = desk.agent("read_rows", json!({"table": "t"})).await;
    let first = first.expect("rows");
    assert_eq!(
        (&first["hasMore"], &first["goOnFrom"]),
        (&json!(true), &json!(200))
    );
    let rest = desk.agent("read_rows", json!({"table": "t", "from": 200}));
    let rest = rest.await.expect("rows");
    assert_eq!(rest["rows"][0][0], "201");
    assert_eq!(
        (&rest["hasMore"], rest.get("goOnFrom")),
        (&json!(false), None)
    );
}

fn copy(path: &str, missing: Option<MissingDatabase>) -> ChatDatabase {
    ChatDatabase {
        is_on_a_server: false,
        name_there: None,
        path: path.into(),
        source: Some(path.into()),
        missing,
        can_be_set_back: missing.is_none(),
        set_back: None,
    }
}

#[tokio::test]
async fn spec_owndata_008_what_has_no_copy_is_listed() {
    let desk = desk();
    let list = || desk.ask::<DatabasesList>("ada", json!({"sessionId": HERS}));
    assert_eq!(list().await.expect("found").get("copies"), None);
    let items = vec![
        copy("dev.db", None),
        copy("big.db", Some(MissingDatabase::TooLarge)),
    ];
    *desk.chats.own.lock().unwrap() = Some(ChatDatabases {
        items,
        is_all: true,
    });
    let found = list().await.expect("found");
    assert_eq!(
        found["copies"],
        json!({
            "items": [
                {"path": "big.db", "source": "big.db", "missing": "too_large", "canSetBack": false},
                {"path": "dev.db", "source": "dev.db", "canSetBack": true},
            ],
            "hasMore": false,
        })
    );
    let many = (0..80).map(|at| copy(&format!("{at}{}.db", "a".repeat(200)), None));
    *desk.chats.own.lock().unwrap() = Some(ChatDatabases {
        items: many.collect(),
        is_all: true,
    });
    let found = list().await.expect("found");
    assert_eq!(found["copies"]["hasMore"], true);
    assert!(found["copies"].to_string().len() <= 5 * 1024);
    let long = copy(&"\u{1}".repeat(500), None);
    *desk.chats.own.lock().unwrap() = Some(ChatDatabases {
        items: vec![long, copy("dev.db", None)],
        is_all: true,
    });
    let found = list().await.expect("found");
    assert_eq!(found["copies"]["items"][0]["path"], "dev.db");
    assert_eq!(found["copies"]["hasMore"], true);
    desk.chats.is_unreadable.store(true, Ordering::SeqCst);
    let found = list().await.expect("found");
    assert_eq!(found["copies"], json!({"items": [], "hasMore": true}));
}

#[tokio::test]
async fn spec_owndata_006_each_refusal_has_its_name() {
    let desk = desk();
    let asks = |who, chat| {
        let asked =
            json!({"requestId": "one", "sessionId": chat, "path": "dev.db", "replaces": true});
        desk.ask::<DatabasesSetBack>(who, asked)
    };
    assert_eq!(asks("ada", HERS).await.expect("done"), json!({}));
    assert_eq!(code(asks("bob", HERS).await), "session_not_found");
    assert_eq!(code(asks("ada", HIS).await), "session_not_found");
    for (ends, wanted) in [
        (Err(ConversationError::TurnRunning), "session_is_working"),
        (Ok(DatabaseOutcome::BeingSetUp), "session_is_working"),
        (Ok(DatabaseOutcome::NoCopy), "database_copy_not_found"),
        (Ok(DatabaseOutcome::ThereNow), "database_there_now"),
        (
            Ok(DatabaseOutcome::Missing(MissingDatabase::InUse)),
            "database_in_use",
        ),
        (
            Ok(DatabaseOutcome::Missing(MissingDatabase::TooLarge)),
            "database_too_large",
        ),
        (
            Ok(DatabaseOutcome::Missing(MissingDatabase::NoRoom)),
            "database_no_room",
        ),
    ] {
        *desk.chats.ends.lock().unwrap() = Some(ends);
        assert_eq!(code(asks("ada", HERS).await), wanted);
    }
    let slow = DatabaseOutcome::Missing(MissingDatabase::TooSlow);
    *desk.chats.ends.lock().unwrap() = Some(Ok(slow));
    let (happened, code, _) = asks("ada", HERS).await.expect_err("nobody can tell");
    assert_eq!((happened, code), (Happened::Unknown, "database_too_slow"));
    let asked = desk.chats.set_back.lock().unwrap();
    assert_eq!((asked.len(), &asked[0]), (9, &("dev.db".into(), true)));
}
