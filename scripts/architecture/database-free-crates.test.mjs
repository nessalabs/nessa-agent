import assert from "node:assert/strict"
import test from "node:test"
import {
  DATABASE_FREE_CRATES,
  databaseTreeArguments,
  databaseViolations,
} from "./database-free-crates.mjs"

test("[RECORDS-001] the session record crate is checked on its own", () => {
  assert.ok(DATABASE_FREE_CRATES.includes("nessa-session-records"))
  const arguments_ = databaseTreeArguments("nessa-session-records", ["--all-features"])
  assert.equal(arguments_[arguments_.indexOf("--package") + 1], "nessa-session-records")
  assert.equal(arguments_.at(-1), "--all-features")
})

test("[RECORDS-001] a graph without a database passes", () => {
  const tree = "records v0.1.0 (/x)\nevent-stream v0.1.0 (https://x)\nserde v1.0.0 (*)\n"
  assert.deepEqual(databaseViolations("records", tree), [])
})

test("[RECORDS-001] a database reached through a dependency is named once", () => {
  const tree =
    "records v0.1.0 (/x)\nevent-stream v0.1.0\nrusqlite v0.37.0\nlibsqlite3-sys v0.35.0\nrusqlite v0.37.0 (*)\n"
  const violations = databaseViolations("records", tree)
  assert.equal(violations.length, 2)
  assert.match(violations[0], /"records" links rusqlite/)
  assert.match(violations[1], /libsqlite3-sys/)
})

test("[RECORDS-001] an answer about nothing fails", () => {
  assert.equal(databaseViolations("records", "").length, 1)
  assert.equal(databaseViolations("records", "other v0.1.0\n").length, 1)
})
