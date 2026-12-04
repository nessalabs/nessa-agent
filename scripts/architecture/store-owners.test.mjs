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
    "crates/nessa-x/src/infrastructure/store.rs: makes the epoch fence's raise and check statements, which crates/nessa-postgres/src/fence.rs or crates/nessa-sql/src/sqlite.rs owns",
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
    ["crates/nessa-deployment/src/domain/epoch.rs", "if fence > self.0 {"],
  ])
  assert.equal(storeOwnerFailures(sources).length, 2)
})
