import assert from "node:assert/strict"
import test from "node:test"
import {
  DATABASE_FREE_CRATES,
  STORE_FREE_CRATES,
  databaseTreeArguments,
  databaseViolations,
  storeViolations,
} from "./database-free-crates.mjs"

const crates = {
  records: { layer: "ports" },
  "our-engine": { layer: "use cases" },
  "our-files": { layer: "I/O tools" },
  "our-store": { layer: "adapters" },
}

test("[RECORDS-001] the session record crate is checked on its own", () => {
  assert.ok(DATABASE_FREE_CRATES.includes("nessa-session-records"))
  const arguments_ = databaseTreeArguments("nessa-session-records", ["--all-features"])
  assert.equal(arguments_[arguments_.indexOf("--package") + 1], "nessa-session-records")
  assert.equal(arguments_.at(-1), "--all-features")
})

test("[RECORDS-001] a graph without a database passes", () => {
  const tree = "records v0.1.0 (/x)\nevent-stream v0.1.0 (https://x)\nserde v1.0.0 (*)\n"
  assert.deepEqual(databaseViolations("records", tree, crates), [])
})

test("[RECORDS-001] a database reached through a dependency is named once", () => {
  const tree =
    "records v0.1.0 (/x)\nevent-stream v0.1.0\nrusqlite v0.37.0\nlibsqlite3-sys v0.35.0\nrusqlite v0.37.0 (*)\n"
  const violations = databaseViolations("records", tree, crates)
  assert.equal(violations.length, 2)
  assert.match(violations[0], /"records" links rusqlite/)
  assert.match(violations[1], /libsqlite3-sys/)
})

test("[RECORDS-001] an answer about nothing fails", () => {
  assert.equal(databaseViolations("records", "", crates).length, 1)
  assert.equal(databaseViolations("records", "other v0.1.0\n", crates).length, 1)
})

test("[RECORDS-001] an I/O tool or adapter of ours is refused by its layer", () => {
  const tree = "records v0.1.0\nour-engine v0.1.0\nour-files v0.1.0\nour-store v0.1.0\n"
  const violations = databaseViolations("records", tree, crates)
  assert.equal(violations.length, 2)
  assert.match(violations[0], /our-files/)
  assert.match(violations[1], /our-store/)
})

test("[RECORDS-004] the client library may not reach the session store", () => {
  const refused = STORE_FREE_CRATES["nessa-client-core"]
  const links = "nessa-client-core v0.1.0\nbridge v0.1.0\nnessa-session-store v0.1.0\n"
  assert.match(
    storeViolations("nessa-client-core", links, refused)[0],
    /connection-store/,
  )
  const free = "nessa-client-core v0.1.0\nnessa-session-records v0.1.0\n"
  assert.deepEqual(storeViolations("nessa-client-core", free, refused), [])
  assert.equal(storeViolations("nessa-client-core", "", refused).length, 1)
})
