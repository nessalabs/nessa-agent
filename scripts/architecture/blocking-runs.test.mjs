import assert from "node:assert/strict"
import test from "node:test"
import { blockingRunViolations, NOT_YET } from "./blocking-runs.mjs"

const file = "crates/nessa-gateway/src/github/infrastructure/token_vault.rs"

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

test("what keeps the run, a handle's own call, words and other crates are not", () => {
  for (const text of [
    "nessa_telemetry::blocking(work)",
    "handle.spawn_blocking(write)",
    "// spawn_blocking(work)",
    'let words = "spawn_blocking(work)";',
  ])
    assert.deepEqual(blockingRunViolations(file, text), [], text)
  assert.deepEqual(
    blockingRunViolations("crates/nessa-sdk/src/lib.rs", "spawn_blocking(work)"),
    [],
  )
})

test("a file on the list leaves it once it keeps its run", () => {
  assert.deepEqual(blockingRunViolations(NOT_YET[0], "spawn_blocking(work)"), [])
  assert.equal(blockingRunViolations(NOT_YET[0], "blocking(work)").length, 1)
})
