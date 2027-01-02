import assert from "node:assert/strict"
import test from "node:test"
import { storeOwnerFailures } from "./store-owners.mjs"

test("a second fence statement outside its owner is refused", () => {
  const sources = new Map([
    [
      "crates/nessa-x/src/infrastructure/store.rs",
      'const RAISE: &str = "UPDATE x_fence SET epoch = greatest(epoch, $1)";',
    ],
    [
      "crates/nessa-postgres/src/fence.rs",
      'format!("UPDATE {table} SET epoch = greatest(epoch, $1)")',
    ],
  ])
  assert.deepEqual(storeOwnerFailures(sources), [
    "crates/nessa-x/src/infrastructure/store.rs: makes the epoch fence's raise and check statements, which crates/nessa-postgres/src/fence.rs or crates/nessa-data/src/sql/sqlite.rs owns",
  ])
})

test("a pool or blocking database made outside the leader is refused", () => {
  const sources = new Map([
    [
      "crates/nessa-x/src/store.rs",
      "let pool = nessa_postgres::Pool::new(&url, options)?;",
    ],
    ["crates/nessa-y/src/store.rs", "let db = BlockingDatabase::open(&url, options)?;"],
    ["crates/nessa-server/src/composition/leader.rs", "BlockingDatabase::open(&url, o)"],
  ])
  assert.equal(storeOwnerFailures(sources).length, 2)
})

test("tests may open their own", () => {
  const sources = new Map([
    ["crates/nessa-x/tests/postgres.rs", "Pool::new(&url, PoolOptions::default())"],
    [
      "crates/nessa-x/src/store.rs",
      "fn a() {}\n#[cfg(test)]\nmod tests { fn b() { BlockingDatabase::open(&url, o); } }",
    ],
  ])
  assert.deepEqual(storeOwnerFailures(sources), [])
})

test("a SQL store opened or an older store reset outside the leader is refused", () => {
  const sources = new Map([
    [
      "crates/nessa-x/src/composition.rs",
      "let s = SqlStore::sqlite(&path, SCHEMA, epoch)?;",
    ],
    ["crates/nessa-y/src/composition.rs", "retire_older_journal(&dir)?;"],
    ["crates/nessa-z/src/store.rs", 'let e = "SELECT epoch FROM x_fence";'],
  ])
  assert.equal(storeOwnerFailures(sources).length, 3)
})

test("a second deposed comparison outside Epoch is refused", () => {
  const sources = new Map([
    ["crates/nessa-x/src/store.rs", "if state.fence != epoch.get() { return Deposed }"],
    ["crates/nessa-y/src/store.rs", "if fence > mine { return Err(Deposed) }"],
    ["crates/nessa-deployment-core/src/epoch.rs", "if fence > self.0 {"],
  ])
  assert.equal(storeOwnerFailures(sources).length, 2)
})

test("a store incarnation written outside its three writers is refused", () => {
  const sources = new Map([
    [
      "crates/nessa-x/src/restore.rs",
      "nessa_gateway::env::write_fresh_incarnation(namespace)?;",
    ],
    ["crates/nessa-q/src/copy.rs", "nessa_gateway::env::forget_incarnation(namespace)?;"],
    ["crates/nessa-y/src/lease.rs", "lease.adopt_restore(store);"],
    ["crates/nessa-z/src/admin.rs", '"UPDATE lease SET store_incarnation = $1"'],
    [
      "crates/nessa-w/src/admin.rs",
      '"UPDATE lease SET epoch = 2, store_incarnation = $1"',
    ],
    [
      "crates/nessa-u/src/admin.rs",
      '"UPDATE lease SET holder = coalesce(holder, $2), store_incarnation = $1"',
    ],
    ["crates/nessa-t/src/lease.rs", "lease.store_incarnation = fresh;"],
    ["crates/nessa-v/src/ledger.rs", '"SELECT 1 FROM rows WHERE store_incarnation = ?1"'],
    [
      "crates/nessa-s/src/ledger.rs",
      '"DELETE FROM r WHERE a = 1 AND r.store_incarnation = ?2"',
    ],
    ["crates/nessa-r/src/check.rs", "if lease.store_incarnation == other {"],
    ["crates/nessa-server-backup/src/restore_command.rs", "write_fresh_incarnation(ns)"],
    ["crates/nessa-server-backup/src/serving_restore.rs", "write_fresh_incarnation(ns)"],
    ["crates/nessa-deployment/tests/leadership.rs", "lease.adopt_restore(store)"],
  ])
  assert.deepEqual(
    storeOwnerFailures(sources).map((failure) => failure.split(":")[0]),
    [
      "crates/nessa-x/src/restore.rs",
      "crates/nessa-q/src/copy.rs",
      "crates/nessa-y/src/lease.rs",
      "crates/nessa-z/src/admin.rs",
      "crates/nessa-w/src/admin.rs",
      "crates/nessa-u/src/admin.rs",
      "crates/nessa-t/src/lease.rs",
    ],
  )
})

test("top-of-file #[cfg(test)] imports do not hide later production violations", () => {
  const sources = new Map([
    [
      "crates/nessa-backup/src/infrastructure/quarantine.rs",
      [
        "#[cfg(test)]",
        "use nessa_local_storage::create_directory_exclusive;",
        "#[cfg(all(test, unix))]",
        "use nessa_local_storage::publish_new;",
        'fn prod() { let q = "SELECT epoch FROM x_fence"; }',
      ].join("\n"),
    ],
    [
      "crates/nessa-x/src/store.rs",
      [
        "#[cfg(test)]",
        'mod tests { fn t() { let s = "}"; BlockingDatabase::open(&url, o); } }',
        "fn prod() {}",
      ].join("\n"),
    ],
  ])
  assert.deepEqual(
    storeOwnerFailures(sources).map((failure) => failure.split(":")[0]),
    ["crates/nessa-backup/src/infrastructure/quarantine.rs"],
  )
})
