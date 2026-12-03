import assert from "node:assert/strict"
import { readFileSync } from "node:fs"
import test from "node:test"
import {
  ALLOWLIST,
  adapterPath,
  allowlistViolations,
  vendorPlacementFailures,
  vendorPlacementViolations,
} from "./vendor-placement.mjs"

const fixture = (name) =>
  readFileSync(new URL(`./fixtures/vendor-placement/${name}`, import.meta.url), "utf8")

const rules = (path, name) =>
  vendorPlacementViolations(path, fixture(name)).map((v) => v.rule)

test("a vendor crate named in domain or application code is refused", () => {
  assert.deepEqual(
    rules("crates/nessa-x/src/domain/store.rs", "domain-names-rusqlite.rs"),
    ["vendor"],
  )
  assert.deepEqual(
    rules("crates/nessa-x/src/application/open.rs", "application-names-postgres.rs"),
    ["vendor", "vendor"],
  )
})

test("a re-export through the adapter crate counts as the vendor crate", () => {
  assert.deepEqual(
    rules("crates/nessa-x/src/application/open.rs", "application-names-adapter-alias.rs"),
    ["vendor"],
  )
})

test("adapter paths, adapter crates and composition may name vendor crates", () => {
  for (const path of [
    "crates/nessa-x/src/infrastructure/store.rs",
    "crates/nessa-x/src/infrastructure.rs",
    "crates/nessa-x/src/adapters/postgres/pool.rs",
    "crates/nessa-local-database/src/lib.rs",
    "crates/nessa-server/src/composition/stores/mod.rs",
  ]) {
    assert.equal(adapterPath(path), true, path)
    assert.deepEqual(rules(path, "application-names-postgres.rs"), [], path)
  }
  assert.equal(adapterPath("crates/nessa-server/src/bootstrap.rs"), false)
})

test("a vendor name inside a string or comment is not a use", () => {
  assert.deepEqual(
    rules("crates/nessa-x/src/domain/note.rs", "domain-mentions-vendor-in-text.rs"),
    [],
  )
})

test("event-stream tables are refused everywhere, adapters and composition included", () => {
  for (const path of [
    "crates/nessa-x/src/infrastructure/streams.rs",
    "crates/nessa-server/src/composition/restore.rs",
  ])
    assert.deepEqual(rules(path, "infrastructure-reads-event-tables.rs"), [
      "event-stream-tables",
    ])
})

test("another crate's schema is refused, composition included; a crate's own is fine", () => {
  assert.deepEqual(
    rules(
      "crates/nessa-server/src/composition/restore.rs",
      "composition-reads-foreign-schema.rs",
    ),
    ["foreign-schema"],
  )
  assert.deepEqual(
    rules("crates/nessa-x/src/infrastructure/store.rs", "infrastructure-own-schema.rs"),
    [],
  )
})

test("an allowlisted break passes until its phase removes it, then the entry must go", () => {
  const path = "crates/nessa-x/src/domain/store.rs"
  const entry = { path, rule: "vendor", phase: "P2-3", since: "2026-12-03" }
  const broken = new Map([[path, fixture("domain-names-rusqlite.rs")]])
  assert.deepEqual(vendorPlacementFailures(broken, [], "2026-12-03").length, 1)
  assert.deepEqual(vendorPlacementFailures(broken, [entry], "2026-12-03"), [])
  const fixed = new Map([[path, "pub struct Store;\n"]])
  assert.match(
    vendorPlacementFailures(fixed, [entry], "2026-12-03")[0],
    /no longer matches/,
  )
})

test("every allowlist entry names its removing phase and the date it was added", () => {
  assert.deepEqual(allowlistViolations(ALLOWLIST, "2026-12-03"), [])
  assert.equal(
    allowlistViolations([{ path: "a.rs", rule: "vendor", phase: "later" }], "2026-12-03")
      .length,
    2,
  )
})
