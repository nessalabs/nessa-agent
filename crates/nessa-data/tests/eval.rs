use nessa_data::{install_eval_hooks, params, Epoch, EvalHooks, SqlError, SqlSchema, SqlStore};
use nessa_timer::clock::os;
use std::{
    fs,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::Duration,
};

struct ControlHooks;

impl EvalHooks for ControlHooks {
    fn store_fence_off(&self) -> bool {
        nessa_eval_control::flag(nessa_eval_control::Flag::StoreFenceOff)
    }

    fn before_statement(&self) {
        nessa_eval_control::before_statement();
    }
}

fn wire_hooks() {
    install_eval_hooks(Arc::new(ControlHooks));
}

static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

fn store_path(data: &Path) -> PathBuf {
    let private = data.join("private");
    nessa_local_storage::create_directory(&private).expect("private");
    private.join("store.sqlite3")
}

const SCHEMA: SqlSchema = SqlSchema {
    name: "eval_items",
    sqlite: "PRAGMA user_version = 1;
CREATE TABLE items(id TEXT PRIMARY KEY, n INTEGER NOT NULL);",
    postgres: "CREATE TABLE items(id text PRIMARY KEY, n bigint NOT NULL);",
    steps: &[],
};

fn epoch(value: u64) -> Epoch {
    Epoch::new(value).expect("epoch")
}

fn faults(folder: &Path, seq: u64, body: &str) {
    fs::write(
        folder.join("faults.json"),
        format!("{{\"seq\":{seq}{body}}}"),
    )
    .expect("faults");
    let seen = folder.join("seen").join("gateway.json");
    let started = os::now();
    while !fs::read_to_string(&seen).is_ok_and(|ack| ack.contains(&format!("\"faults\":{seq}"))) {
        assert!(
            started.elapsed() < Duration::from_secs(5),
            "faults never applied"
        );
        os::sleep(Duration::from_millis(5));
    }
}

fn statements(store: &SqlStore) -> Duration {
    let started = os::now();
    store
        .read(|tx| {
            for _ in 0..20 {
                tx.query("SELECT id FROM items", params![])?;
            }
            Ok::<_, SqlError>(())
        })
        .expect("reads");
    started.elapsed()
}

fn seeded(path: &Path) -> SqlStore {
    let store = SqlStore::sqlite(path, SCHEMA, epoch(1)).expect("first");
    store
        .write(|tx| tx.execute("INSERT INTO items(id, n) VALUES(?1, 1)", params!["a"]))
        .expect("insert");
    store
}

#[test]
fn spec_evalworld_009_slow_store_delays_statements() {
    let _turn = ONE_AT_A_TIME
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    wire_hooks();
    let control = tempfile::tempdir().expect("control");
    let data = tempfile::tempdir().expect("data");
    let _running = nessa_eval_control::start(control.path(), "gateway").expect("start");
    let store = seeded(&store_path(data.path()));
    assert!(statements(&store) < Duration::from_millis(40));
    faults(control.path(), 1, r#","slowStore":{"seed":5,"maxMs":30}"#);
    assert!(statements(&store) >= Duration::from_millis(40));
}

#[test]
fn spec_evalworld_009_slow_store_cleared() {
    let _turn = ONE_AT_A_TIME
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    wire_hooks();
    let control = tempfile::tempdir().expect("control");
    let data = tempfile::tempdir().expect("data");
    let _running = nessa_eval_control::start(control.path(), "gateway").expect("start");
    let store = seeded(&store_path(data.path()));
    faults(control.path(), 1, r#","slowStore":{"seed":5,"maxMs":30}"#);
    assert!(statements(&store) >= Duration::from_millis(40));
    faults(control.path(), 2, "");
    assert!(statements(&store) < Duration::from_millis(40));
}

#[test]
fn spec_evalworld_010_fence_flag_lets_deposed_write() {
    let _turn = ONE_AT_A_TIME
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    wire_hooks();
    let control = tempfile::tempdir().expect("control");
    let data = tempfile::tempdir().expect("data");
    let _running = nessa_eval_control::start(control.path(), "gateway").expect("start");
    let path = store_path(data.path());
    let first = seeded(&path);
    let _successor = SqlStore::sqlite(&path, SCHEMA, epoch(2)).expect("successor");
    let zombie =
        || first.write(|tx| tx.execute("UPDATE items SET n = n + 1 WHERE id = ?1", params!["a"]));
    assert!(matches!(zombie(), Err(SqlError::Deposed)));
    faults(control.path(), 1, r#","flags":["store-fence-off"]"#);
    assert_eq!(zombie().expect("the fence is off"), 1);
    faults(control.path(), 2, "");
    assert!(matches!(zombie(), Err(SqlError::Deposed)));
}

#[test]
fn a_store_built_without_the_world_keeps_its_fence() {
    let _turn = ONE_AT_A_TIME
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let data = tempfile::tempdir().expect("data");
    let path = store_path(data.path());
    let first = SqlStore::sqlite(&path, SCHEMA, epoch(1)).expect("first");
    let _successor = SqlStore::sqlite(&path, SCHEMA, epoch(2)).expect("successor");
    assert!(!nessa_eval_control::flag(
        nessa_eval_control::Flag::StoreFenceOff
    ));
    let late = first.write(|tx| tx.execute("INSERT INTO items(id, n) VALUES(?1, 1)", params!["b"]));
    assert!(matches!(late, Err(SqlError::Deposed)));
}
