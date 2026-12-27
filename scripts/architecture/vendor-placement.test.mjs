import assert from "node:assert/strict"
import { readFileSync } from "node:fs"
import test from "node:test"
import { fileURLToPath } from "node:url"
import { loadAllowlist } from "./logical-gateway.mjs"
import {
  adapterCrates,
  addedAllowlistEntries,
  adapterPath,
  allowlistViolations,
  cargoRenameViolations,
  vendorPlacementFailures,
  vendorPlacementViolations,
} from "./vendor-placement.mjs"

const fixture = (name) =>
  readFileSync(new URL(`./fixtures/vendor-placement/${name}`, import.meta.url), "utf8")

const ADAPTERS = ["crates/nessa-data"]
const rules = (path, name) =>
  vendorPlacementViolations(path, fixture(name), ADAPTERS).map((v) => v.rule)
const root = fileURLToPath(new URL("../..", import.meta.url))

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

test("nessa-sdk's root may name adapter crates, which it re-exports, and no vendor", () => {
  const root = "crates/nessa-sdk/src/lib.rs"
  assert.deepEqual(rules(root, "application-names-adapter-alias.rs"), [])
  assert.deepEqual(rules(root, "domain-names-rusqlite.rs"), ["vendor"])
})

test("adapter paths, adapter crates and composition may name vendor crates", () => {
  for (const path of [
    "crates/nessa-x/src/infrastructure/store.rs",
    "crates/nessa-x/src/infrastructure.rs",
    "crates/nessa-x/src/adapters/postgres/pool.rs",
    "crates/nessa-data/src/local/mod.rs",
    "crates/nessa-server/src/composition/stores/mod.rs",
  ]) {
    assert.equal(adapterPath(path, ADAPTERS), true, path)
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
  const entry = { path, rule: "vendor", phase: "P2-3", count: 1, since: "2026-12-03" }
  const broken = new Map([[path, fixture("domain-names-rusqlite.rs")]])
  assert.deepEqual(vendorPlacementFailures(broken, [], "2026-12-03").length, 1)
  assert.deepEqual(vendorPlacementFailures(broken, [entry], "2026-12-03"), [])
  const fixed = new Map([[path, "pub struct Store;\n"]])
  assert.match(
    vendorPlacementFailures(fixed, [entry], "2026-12-03")[0],
    /matches fewer breaks than its count/,
  )
})

test("every allowlist entry names its removing phase, its count and the date it was added", () => {
  assert.deepEqual(allowlistViolations(loadAllowlist(root), "2026-12-03"), [])
  assert.equal(
    allowlistViolations([{ path: "a.rs", rule: "vendor", phase: "later" }], "2026-12-03")
      .length,
    3,
  )
})

test("an allowlisted file may not gain more breaks than its entry counts", () => {
  const path = "crates/nessa-x/src/domain/store.rs"
  const twice = new Map([[path, fixture("application-names-postgres.rs")]])
  const one = { path, rule: "vendor", phase: "P2-3", count: 1, since: "2026-12-03" }
  const two = { ...one, count: 2 }
  assert.equal(vendorPlacementFailures(twice, [one], "2026-12-03").length, 1)
  assert.deepEqual(vendorPlacementFailures(twice, [two], "2026-12-03"), [])
  assert.match(addedAllowlistEntries([one], [two])[0], /added or raised/)
})

test("a domain or application module named infrastructure is still not an adapter", () => {
  assert.equal(adapterPath("crates/nessa-x/src/domain/infrastructure.rs"), false)
  assert.equal(adapterPath("crates/nessa-x/src/application/adapters/pool.rs"), false)
  assert.deepEqual(
    rules(
      "crates/nessa-x/src/domain/infrastructure.rs",
      "domain-infrastructure-named.rs",
    ),
    ["vendor"],
  )
})

test("every aws_ crate is a vendor crate", () => {
  assert.deepEqual(
    rules("crates/nessa-x/src/application/table.rs", "application-names-aws.rs"),
    ["vendor"],
  )
})

test("include_bytes!, brackets and raw strings read a schema too; a commented one does not", () => {
  const found = vendorPlacementViolations(
    "crates/nessa-x/src/domain/schema.rs",
    fixture("domain-includes-foreign-schema.rs"),
  )
  assert.deepEqual(
    found.map((v) => [v.rule, v.line]),
    [["foreign-schema", 3]],
  )
})

test("a vendor crate renamed in a manifest is refused outside adapter crates", () => {
  const manifest = fixture("renamed-vendor.toml")
  assert.deepEqual(
    cargoRenameViolations("crates/nessa-x/Cargo.toml", manifest, ADAPTERS).map(
      (v) => v.line,
    ),
    [5, 6],
  )
  assert.deepEqual(
    cargoRenameViolations("crates/nessa-data/Cargo.toml", manifest, ADAPTERS),
    [],
  )
  assert.match(
    vendorPlacementFailures(
      new Map(),
      [],
      "2026-12-03",
      new Map([["crates/nessa-x/Cargo.toml", manifest]]),
    )[0],
    /rusqlite is renamed/,
  )
})

test("a crate is an adapter crate when its own manifest says so", () => {
  const manifests = new Map([
    ["crates/nessa-postgres/Cargo.toml", fixture("adapter-crate.toml")],
    ["crates/nessa-x/Cargo.toml", fixture("renamed-vendor.toml")],
  ])
  assert.deepEqual(adapterCrates(manifests), ["crates/nessa-postgres"])
  assert.equal(
    adapterPath("crates/nessa-postgres/src/pool.rs", adapterCrates(manifests)),
    true,
  )
  assert.deepEqual(adapterCrates(new Map([["Cargo.toml", "[workspace]\n"]])), [])
})

test("the repository's adapter crates are declared in their manifests", async () => {
  const { crateManifests } = await import("./logical-gateway.mjs")
  assert.ok(adapterCrates(crateManifests(root)).includes("crates/nessa-data"))
})

test("an allowlist file may only lose entries", () => {
  const entry = { path: "a.rs", rule: "vendor", count: 1, since: "2026-12-03" }
  const other = { path: "b.rs", rule: "vendor", count: 1, since: "2026-12-03" }
  assert.deepEqual(addedAllowlistEntries([entry, other], [entry]), [])
  assert.match(addedAllowlistEntries([entry], [entry, other])[0], /only shrinks/)
})

test("an entry may follow the file that git says was renamed, and no other", () => {
  const at = (path, rule = "vendor", count = 1) => ({ path, rule, count })
  const old = at("crates/nessa-x/src/record.rs")
  const moved = at("crates/nessa-y/src/record.rs")
  const renames = new Map([[moved.path, old.path]])
  const added = (after, renamed = renames) =>
    addedAllowlistEntries([old], after, renamed).length
  assert.equal(added([moved]), 0)
  assert.equal(added([moved], new Map()), 1)
  assert.equal(added([at("crates/nessa-z/src/new.rs")]), 1)
  assert.equal(added([old, moved]), 1)
  assert.equal(added([at(moved.path, "event-stream-tables")]), 1)
  assert.equal(added([at(moved.path, "vendor", 2)]), 1)
})

test("a crate that says it is an adapter crate may not have a domain or application layer", () => {
  const manifests = new Map([
    ["crates/nessa-x/Cargo.toml", fixture("adapter-crate.toml")],
  ])
  const files = new Map([
    ["crates/nessa-x/src/application/open.rs", fixture("domain-names-rusqlite.rs")],
  ])
  assert.match(
    vendorPlacementFailures(files, [], "2026-12-03", manifests).join("\n"),
    /says it is an adapter crate, and an adapter crate has no domain or application layer/,
  )
})

test("test code and test-support modules may name adapter crates, without false exemptions", () => {
  const manifests = new Map([
    ["crates/nessa-data/Cargo.toml", fixture("adapter-crate.toml")],
  ])
  const roots = ["crates/nessa-x/src/lib.rs"]
  const allowed = new Map([
    [
      "crates/nessa-x/src/lib.rs",
      '#[cfg(any(test, feature = "test-support"))]\npub mod testing;\nmod foo;\n',
    ],
    ["crates/nessa-x/src/testing.rs", "use nessa_data::local::Store;\n"],
    [
      "crates/nessa-x/src/foo.rs",
      '#[cfg(feature = "test-support")]\nmod bar;\n#[cfg(test)]\nmod tests { use nessa_data::local::Store; }\n',
    ],
    ["crates/nessa-x/src/foo/bar.rs", "use nessa_data::local::Store;\n"],
  ])
  assert.deepEqual(
    vendorPlacementFailures(allowed, [], "2026-12-03", manifests, roots),
    [],
  )

  const commented = new Map([
    [
      "crates/nessa-x/src/lib.rs",
      '// #[cfg(feature = "test-support")] mod prod;\nmod prod;\n',
    ],
    ["crates/nessa-x/src/prod.rs", "use nessa_data::local::Store;\n"],
  ])
  assert.equal(
    vendorPlacementFailures(commented, [], "2026-12-03", manifests, roots).length,
    1,
  )

  const dual = new Map([
    [
      "crates/nessa-x/src/lib.rs",
      '#[cfg(feature = "test-support")] mod shared;\nmod shared;\n',
    ],
    ["crates/nessa-x/src/shared.rs", "use nessa_data::local::Store;\n"],
  ])
  assert.equal(
    vendorPlacementFailures(dual, [], "2026-12-03", manifests, roots).length,
    1,
  )

  const nonTestAny = new Map([
    [
      "crates/nessa-x/src/lib.rs",
      '#[cfg(any(unix, feature = "test-support"))] mod unix_prod;\n',
    ],
    ["crates/nessa-x/src/unix_prod.rs", "use nessa_data::local::Store;\n"],
  ])
  assert.equal(
    vendorPlacementFailures(nonTestAny, [], "2026-12-03", manifests, roots).length,
    1,
  )

  const wrongDir = new Map([
    ["crates/nessa-x/src/lib.rs", "mod foo;\nmod bar;\n"],
    [
      "crates/nessa-x/src/foo.rs",
      '#[cfg(feature = "test-support")] mod bar;\n',
    ],
    ["crates/nessa-x/src/bar.rs", "use nessa_data::local::Store;\n"],
  ])
  assert.equal(
    vendorPlacementFailures(wrongDir, [], "2026-12-03", manifests, roots).length,
    1,
  )
})
