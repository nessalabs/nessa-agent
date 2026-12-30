import assert from "node:assert/strict"
import test from "node:test"
import { blockingRunViolations } from "./blocking-runs.mjs"

const file = "crates/nessa-gateway-work/src/github/token_vault.rs"

test("[DEVRUN-002|test|blocking-keeps-its-run] blocking work that would lose its run is refused", () => {
  for (const text of [
    "tokio::task::spawn_blocking(work)",
    "use tokio::task::{spawn_blocking, JoinHandle};",
    "task::spawn_blocking(move || work())",
    "spawn_blocking(work)",
    "let begin = tokio::task::spawn_blocking;",
  ])
    assert.equal(blockingRunViolations(file, text).length, 1, text)
  for (const area of ["desk", "machines", "people", "sessions", "work"]) {
    const path = `crates/nessa-gateway-${area}/src/lib.rs`
    assert.equal(blockingRunViolations(path, "spawn_blocking(work)").length, 1, path)
  }
})

test("what was moved out of the gateway is still held to it", () => {
  for (const file of [
    "crates/nessa-gateway-work/src/installed_apps/store.rs",
    "crates/nessa-installed-apps/src/store_work.rs",
  ])
    assert.equal(blockingRunViolations(file, "spawn_blocking(work)").length, 1, file)
})

test("all workspace crates are checked; owners, test code, handles, and comments are allowed", () => {
  for (const text of [
    "nessa_telemetry::blocking(work)",
    "handle.spawn_blocking(write)",
    "// spawn_blocking(work)",
    'let words = "spawn_blocking(work)";',
    "#[cfg(test)]\nmod tests { fn t() { tokio::task::spawn_blocking(work); } }",
  ])
    assert.deepEqual(blockingRunViolations(file, text), [], text)
  for (const path of [
    "crates/nessa-sdk/src/lib.rs",
    "crates/nessa-brand-new/src/worker.rs",
  ])
    assert.equal(blockingRunViolations(path, "spawn_blocking(work)").length, 1, path)
  for (const owner of [
    "crates/nessa-telemetry/src/application/run.rs",
    "crates/nessa-local-storage/src/read_workers/mod.rs",
    "crates/nessa-sdk/src/tests.rs",
  ])
    assert.deepEqual(blockingRunViolations(owner, "spawn_blocking(work)"), [], owner)
})
