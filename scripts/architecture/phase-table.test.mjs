import assert from "node:assert/strict"
import { readFileSync } from "node:fs"
import test from "node:test"
import {
  appendOnlyPaths,
  changedFiles,
  dependencyViolations,
  inventoryHits,
  inventoryViolations,
  laneViolations,
  ledgerViolations,
  outcomeOrder,
  ownerOf,
  partitionViolations,
  renderOutcomes,
  stressViolations,
  titlePhase,
  treeChecks,
  untitledViolations,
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
  const added = new Set(["crates/nessa-deployment/src/application/mod.rs"])
  assert.deepEqual(laneViolations(table(), "P2-0", changed, { added }), [])
  assert.deepEqual(laneViolations(table(), "P2-0", changed), [
    "crates/nessa-deployment/src/application/mod.rs: P2-0 may create this stub for P2-2, not edit it",
  ])
  assert.deepEqual(
    laneViolations(table(), "P2-0", ["crates/nessa-issues/src/infrastructure/store.rs"]),
    ["crates/nessa-issues/src/infrastructure/store.rs: owned by P2-3, not P2-0"],
  )
  assert.deepEqual(laneViolations(table(), "P2-0", ["README.md"]), [
    "README.md: owned by no phase, not P2-0",
  ])
  assert.deepEqual(
    laneViolations(table(), "P2-3", [
      "Cargo.lock",
      "docs/design/logical-gateway/storage-outcomes.md",
    ]),
    [],
  )
})

test("check 2: wiring files and crate tests are shared, wiring append-only", () => {
  const dir = (path) => path === "crates/nessa-auth/src/adapters/local/registry/"
  const shared = [
    "crates/nessa-auth/Cargo.toml",
    "crates/nessa-auth/src/adapters/mod.rs",
    "crates/nessa-auth/src/lib.rs",
    "crates/nessa-auth/src/adapters/local/registry.rs",
    "crates/nessa-auth/tests/registry.rs",
  ]
  assert.deepEqual(laneViolations(table(), "P2-3", shared, { present: dir }), [])
  assert.deepEqual(
    appendOnlyPaths(table(), "P2-3", shared, dir),
    shared.filter((path) => !path.includes("/tests/")),
  )
  assert.deepEqual(
    laneViolations(table(), "P2-3", ["crates/nessa-auth/src/adapters/local/registry.rs"]),
    ["crates/nessa-auth/src/adapters/local/registry.rs: owned by no phase, not P2-3"],
  )
})

test("check 2: another phase's outcome file may change only in its site lines", () => {
  const path = "docs/design/logical-gateway/outcomes/P2-2.json"
  const sites =
    '@@ -4 +4 @@\n-      "crates/a/src/old.rs",\n+      "crates/a/src/new.rs",\n'
  const note = '@@ -9 +9 @@\n-    "note": "a"\n+    "note": "b"\n'
  assert.deepEqual(
    laneViolations(table(), "P2-3", [path], { patches: new Map([[path, sites]]) }),
    [],
  )
  assert.equal(
    laneViolations(table(), "P2-3", [path], { patches: new Map([[path, note]]) }).length,
    1,
  )
})

test("an untitled pull request may not touch what only a phase creates", () => {
  assert.equal(titlePhase("P2-3: every other store"), "P2-3")
  assert.equal(titlePhase("Fix AP2-3x"), null)
  assert.deepEqual(untitledViolations(table(), ["src/desktop/app.tsx"]), [])
  assert.match(
    untitledViolations(table(), ["crates/nessa-deployment/src/application/lease.rs"])[0],
    /P2-2/,
  )
  assert.match(
    untitledViolations(table(), ["docs/design/logical-gateway/allowlist/P2-3.json"])[0],
    /P2-3/,
  )
})

test("check 1: a path nested in another phase's entry needs the phases ordered", () => {
  const broken = table()
  broken.phases["P2-1"].repository = "nessalabs/nessa-agent"
  broken.phases["P2-1"].creates = ["crates/nessa-deployment/src/domain/extra.rs"]
  assert.match(
    partitionViolations(broken, everything).join("\n"),
    /P2-1 claims a path inside crates\/nessa-deployment\/src\/domain\/ of P2-0, and neither phase consumes the other/,
  )
})

test("check 2: the changed files come from git, both sides of a rename included", () => {
  const files = changedFiles(
    "M\tCargo.toml\nR087\tcrates/a/src/old.rs\tcrates/a/src/new.rs\nA\tcrates/b/Cargo.toml\n",
  )
  assert.deepEqual(files, [
    { status: "M", paths: ["Cargo.toml"] },
    { status: "R", paths: ["crates/a/src/old.rs", "crates/a/src/new.rs"] },
    { status: "A", paths: ["crates/b/Cargo.toml"] },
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

test("check 3: a removed line is caught even when it starts with dashes", () => {
  const failures = ledgerViolations(table(), "P2-0", [
    ["docs/adr/README.md", fixture("dash-line-removed.patch")],
  ])
  assert.deepEqual(failures, [
    'docs/adr/README.md: an append-only file only grows; "--- a page break" was removed or changed',
  ])
})

test("check 3: a list line may gain a trailing comma, and an unchanged line may move", () => {
  assert.deepEqual(
    ledgerViolations(table(), "P2-0", [
      ["scripts/state-docs/probe-models.mjs", fixture("trailing-comma-appended.patch")],
    ]),
    [],
  )
  assert.deepEqual(
    ledgerViolations(table(), "P2-0", [
      ["docs/adr/README.md", fixture("line-moved.patch")],
    ]),
    [],
  )
  assert.equal(
    ledgerViolations(table(), "P2-0", [["docs/adr/README.md", null]]).length,
    1,
  )
})

test("check 3: a new workspace member must be a crate the phase owns", () => {
  const failures = ledgerViolations(table(), "P2-0", [
    ["Cargo.toml", fixture("members-appended.patch")],
  ])
  assert.deepEqual(failures, [
    "Cargo.toml: P2-0 adds workspace member crates/nessa-postgres, a crate it does not own",
  ])
  assert.deepEqual(
    ledgerViolations(table(), "P2-2", [
      ["Cargo.toml", fixture("members-continuation.patch")],
    ]),
    [],
  )
  assert.deepEqual(
    ledgerViolations(table(), "P2-0", [
      ["Cargo.toml", fixture("members-multiline-single.patch")],
    ]),
    [
      "Cargo.toml: P2-0 adds workspace member crates/nessa-postgres, a crate it does not own",
    ],
  )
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
  assert.deepEqual(
    inventoryHits(
      "crates/nessa-x/src/infrastructure/export.rs",
      fixture("store-connection-opened.rs"),
    ),
    ["store"],
  )
  assert.deepEqual(
    inventoryHits(
      "crates/nessa-x/src/infrastructure/peer.rs",
      fixture("connection-without-sqlite.rs"),
    ),
    [],
  )
  assert.deepEqual(
    inventoryHits(
      "crates/nessa-x/src/application/index.rs",
      fixture("lock-in-application.rs"),
    ),
    ["process-local map"],
  )
  assert.deepEqual(
    inventoryHits(
      "crates/nessa-server/src/composition/helper.rs",
      fixture("thread-in-composition.rs"),
    ),
    ["boot loop"],
  )
  const sources = new Map([
    ["crates/nessa-issues/src/infrastructure/store.rs", fixture("store-opened.rs")],
    ["crates/nessa-x/src/infrastructure/store.rs", fixture("store-opened.rs")],
  ])
  assert.deepEqual(inventoryViolations(table(), sources, everything), [
    "crates/nessa-x/src/infrastructure/store.rs: a store with no row in docs/design/logical-gateway/outcomes/",
  ])
})

test("check 5: every outcome row names sites that exist", () => {
  const gone = (path) =>
    path !== "crates/nessa-sdk/src/infrastructure/session_storage/record.rs"
  assert.deepEqual(inventoryViolations(table(), new Map(), everything), [])
  assert.deepEqual(
    inventoryViolations(table(), new Map(), (path) => !gone(path)),
    ["outcome S10: crates/nessa-issues/src/infrastructure/store.rs does not exist"],
  )
})

test("outcome rows are ordered by group, then number, then suffix", () => {
  const ids = ["B2", "A10", "S1b", "N1", "S10", "A2", "S1", "C1"]
  assert.deepEqual(
    ids
      .map((id) => ({ id }))
      .sort(outcomeOrder)
      .map((row) => row.id),
    ["S1", "S1b", "S10", "N1", "A2", "A10", "B2", "C1"],
  )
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
