import assert from "node:assert/strict"
import { readFileSync } from "node:fs"
import test from "node:test"
import {
  dependencyViolations,
  inventoryHits,
  inventoryViolations,
  laneViolations,
  ledgerViolations,
  ownerOf,
  partitionViolations,
  renderOutcomes,
  stressViolations,
  treeChecks,
} from "./phase-table.mjs"

const fixture = (name) =>
  readFileSync(new URL(`./fixtures/phase-table/${name}`, import.meta.url), "utf8")
const table = () => JSON.parse(fixture("phases.json"))
const everything = () => true

test("the fixture table is a partition", () => {
  assert.deepEqual(partitionViolations(table(), everything), [])
})

test("check 1: one path owned by two phases is refused", () => {
  const broken = table()
  broken.phases["P2-3"].owns.push(
    "crates/nessa-sdk/src/infrastructure/session_storage/record.rs",
  )
  assert.match(partitionViolations(broken, everything)[0], /owned by P2-2 and P2-3/)
})

test("check 1: a ledger owned by a phase is refused", () => {
  const broken = table()
  broken.phases["P2-0"].owns.push("docs/adr/README.md")
  assert.match(partitionViolations(broken, everything)[0], /ledger file is append-only/)
})

test("check 1: an owned path that does not exist must be listed under creates", () => {
  const missing = (entry) => entry !== "crates/nessa-issues/src/infrastructure/store.rs"
  assert.match(
    partitionViolations(table(), missing)[0],
    /does not exist; list a new path under creates/,
  )
})

test("check 1: a stub must be owned by a later phase that consumes the stubbing phase", () => {
  const broken = table()
  broken.phases["P2-2"].stubs.push("crates/nessa-deployment/src/lib.rs")
  assert.match(
    partitionViolations(broken, everything)[0],
    /P2-2 stubs it for P2-0, which does not consume P2-2/,
  )
})

test("a nested path belongs to the most specific entry", () => {
  assert.equal(
    ownerOf(table(), "crates/nessa-conversation/src/application/service.rs"),
    "P2-3",
  )
  assert.equal(
    ownerOf(table(), "crates/nessa-conversation/src/application/ports/usage.rs"),
    "P2-5",
  )
})

test("check 2: a phase PR stays in its lane, ledgers and its own stubs included", () => {
  const changed = [
    "crates/nessa-deployment/src/domain/epoch.rs",
    "crates/nessa-deployment/src/application/mod.rs",
    "Cargo.toml",
  ]
  assert.deepEqual(laneViolations(table(), "P2-0", changed), [])
  assert.deepEqual(
    laneViolations(table(), "P2-0", ["crates/nessa-issues/src/infrastructure/store.rs"]),
    ["crates/nessa-issues/src/infrastructure/store.rs: owned by P2-3, not P2-0"],
  )
  assert.deepEqual(laneViolations(table(), "P2-0", ["README.md"]), [
    "README.md: owned by no phase, not P2-0",
  ])
})

test("check 3: ledgers only grow, an inline list may gain items", () => {
  assert.deepEqual(
    ledgerViolations(table(), "P2-2", [
      ["Cargo.toml", fixture("members-appended.patch")],
    ]),
    [],
  )
  const removed = ledgerViolations(table(), "P2-2", [
    ["Cargo.toml", fixture("members-removed.patch")],
  ])
  assert.match(removed[0], /only grows/)
  const rewritten = ledgerViolations(table(), "P2-0", [
    ["docs/adr/README.md", fixture("index-row-rewritten.patch")],
  ])
  assert.match(rewritten[0], /only grows; "\| 9 \| \[252\]/)
})

test("check 3: a new workspace member must be a crate the phase owns", () => {
  const failures = ledgerViolations(table(), "P2-0", [
    ["Cargo.toml", fixture("members-appended.patch")],
  ])
  assert.deepEqual(failures, [
    "Cargo.toml: P2-0 adds workspace member crates/nessa-postgres, a crate it does not own",
  ])
})

test("check 4: a new crate depends only on main or on a phase it consumes", () => {
  const packages = [
    {
      dir: "crates/nessa-model-egress",
      paths: ["crates/nessa-postgres", "crates/nessa-types"],
    },
    { dir: "crates/nessa-postgres", paths: [] },
    { dir: "crates/nessa-types", paths: [] },
  ]
  assert.deepEqual(
    dependencyViolations(table(), "P2-5", packages, new Set(["crates/nessa-types"])),
    [],
  )
  const lonely = table()
  lonely.phases["P2-5"].consumes = []
  assert.match(
    dependencyViolations(lonely, "P2-5", packages, new Set(["crates/nessa-types"]))[0],
    /depends on crates\/nessa-postgres, which is not on main/,
  )
})

test("check 5: a store, boot loop or process-local map needs an outcome row", () => {
  assert.deepEqual(
    inventoryHits(
      "crates/nessa-x/src/application/cache.rs",
      fixture("store-in-application.rs"),
    ),
    ["process-local map"],
  )
  assert.deepEqual(
    inventoryHits(
      "crates/nessa-x/src/infrastructure/store.rs",
      fixture("store-opened.rs"),
    ),
    ["store"],
  )
  assert.deepEqual(
    inventoryHits(
      "crates/nessa-x/src/infrastructure/error.rs",
      fixture("store-only-in-tests.rs"),
    ),
    [],
  )
  const sources = new Map([
    ["crates/nessa-issues/src/infrastructure/store.rs", fixture("store-opened.rs")],
    ["crates/nessa-x/src/infrastructure/store.rs", fixture("store-opened.rs")],
  ])
  assert.deepEqual(inventoryViolations(table(), sources, everything), [
    "crates/nessa-x/src/infrastructure/store.rs: a store with no row in docs/design/logical-gateway/phases.json outcomes",
  ])
})

test("check 5: a port outcome names a port its phase or an earlier one provides", () => {
  const broken = table()
  broken.outcomes[0].parts[0].ports = ["SandboxProvider"]
  assert.match(
    inventoryViolations(broken, new Map(), everything)[0],
    /SandboxProvider is provided by neither P2-3/,
  )
  assert.deepEqual(inventoryViolations(table(), new Map(), everything), [])
})

test("check 6: every phase names stress, and a phase's own PR carries its steps", () => {
  assert.deepEqual(
    stressViolations(table(), null, () => false),
    [],
  )
  assert.deepEqual(
    stressViolations(table(), "P2-0", () => false),
    [],
  )
  assert.deepEqual(
    stressViolations(table(), "P2-2", () => false),
    ["P2-2: stress step leaderKill does not exist in this tree"],
  )
  const silent = table()
  silent.phases["P2-3"].stress = []
  assert.match(
    stressViolations(silent, null, everything)[0],
    /P2-3: names no stress step/,
  )
})

test("the outcome page is rendered from the table", () => {
  const page = renderOutcomes(table())
  assert.match(
    page,
    /\| S10 \| Issue store \| `crates\/nessa-issues\/src\/infrastructure\/store.rs` \| Port `IssueStore`, P2-3 \|/,
  )
})

test("the repository's table, outcomes and code agree", () => {
  const root = new URL("../..", import.meta.url).pathname
  assert.deepEqual(treeChecks(root).failures, [])
})
