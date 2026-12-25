import assert from "node:assert/strict"
import { readFileSync } from "node:fs"
import test from "node:test"
import { fileURLToPath } from "node:url"
import {
  changedFiles,
  doneViolations,
  newPaths,
  inventoryHits,
  inventoryViolations,
  laneViolations,
  outcomeOrder,
  ownerOf,
  partitionViolations,
  PLACEHOLDER,
  renderOutcomes,
  stepPath,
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
  broken.phases["P2-3"].owns.push("crates/nessa-session-store/src/record.rs")
  assert.match(partitionViolations(broken, everything)[0], /owned by P2-2 and P2-3/)
})

test("check 1: one port provided by two phases is refused", () => {
  const broken = table()
  broken.phases["P2-3"].provides.push("AuditSink")
  assert.match(
    partitionViolations(broken, everything)[0],
    /AuditSink: provided by P2-2 and P2-3/,
  )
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

test("check 1: a path nested in another phase's entry needs the phases ordered", () => {
  const broken = table()
  broken.phases["P2-1"].repository = "nessalabs/nessa-agent"
  broken.phases["P2-1"].creates = ["crates/nessa-deployment/src/domain/extra.rs"]
  assert.match(
    partitionViolations(broken, everything).join("\n"),
    /P2-1 claims a path inside crates\/nessa-deployment\/src\/domain\/ of P2-0, and neither phase consumes the other/,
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

test("check 2: a phase may change its own files, earlier phases' files and unowned files", () => {
  const changed = [
    "crates/nessa-deployment/src/application/lease.rs",
    "crates/nessa-deployment/src/lib.rs",
    "crates/nessa-deployment/Cargo.toml",
    "Cargo.toml",
    "crates/nessa-auth/src/lib.rs",
  ]
  assert.deepEqual(laneViolations(table(), "P2-2", changed), [])
  assert.deepEqual(
    laneViolations(table(), "P2-5", [
      "crates/nessa-conversation/src/application/service.rs",
    ]),
    [],
  )
})

test("check 2: a phase may not change a later phase's files, except to create its stubs", () => {
  assert.deepEqual(
    laneViolations(table(), "P2-0", ["crates/nessa-issues/src/infrastructure/store.rs"]),
    [
      "crates/nessa-issues/src/infrastructure/store.rs: owned by P2-3, a later phase; not P2-0",
    ],
  )
  const stub = "crates/nessa-deployment/src/application/mod.rs"
  assert.deepEqual(laneViolations(table(), "P2-0", [stub], new Set([stub])), [])
  assert.equal(laneViolations(table(), "P2-0", [stub]).length, 1)
})

test("check 2: a phase may not change the files of a phase that may run beside it", () => {
  const parallel = table()
  parallel.phases["P2-5"].consumes = ["P2-2"]
  assert.deepEqual(
    laneViolations(parallel, "P2-5", ["crates/nessa-issues/src/infrastructure/store.rs"]),
    [
      "crates/nessa-issues/src/infrastructure/store.rs: owned by P2-3, a phase that may run beside it; not P2-5",
    ],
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

test("a renamed or copied file is new at its destination", () => {
  const files = changedFiles(
    "A\tcrates/b/Cargo.toml\nR100\tscripts/example.rs\tcrates/nessa-deployment/src/application/lease.rs\nC090\ta.rs\tb.rs\nM\tCargo.toml\n",
  )
  assert.deepEqual(
    [...newPaths(files)],
    ["crates/b/Cargo.toml", "crates/nessa-deployment/src/application/lease.rs", "b.rs"],
  )
  const moved = [...newPaths(files)].filter((path) =>
    path.startsWith("crates/nessa-deployment"),
  )
  assert.match(untitledViolations(table(), moved)[0], /P2-2/)
})

test("a phase is named only at the start of a title", () => {
  assert.equal(titlePhase("P2-3: every other store"), "P2-3")
  assert.equal(titlePhase("Flake after P2-2 merged"), null)
  assert.equal(titlePhase("Fix AP2-3x"), null)
  assert.equal(titlePhase("P2-H: hosted cell"), "P2-H")
  assert.equal(titlePhase("P3-1: multi-org cell"), "P3-1")
  assert.equal(titlePhase("P3-6: org move"), "P3-6")
  assert.equal(titlePhase("P3-7: no such phase"), null)
  assert.equal(titlePhase("P3.1: dotted id"), null)
  assert.equal(titlePhase("P2-5a: build thread"), null)
  assert.equal(titlePhase("ENT-0b: enterprise domain"), "ENT-0")
  assert.equal(titlePhase("ENT-6a: enterprise desktop mock"), "ENT-6")
  assert.equal(titlePhase("ENT-2: organization link"), "ENT-2")
  assert.equal(titlePhase("ENT-9: no such stream"), null)
  assert.equal(titlePhase("ENT-0c: no such split"), null)
  assert.equal(titlePhase("E2a: an eval engine phase, not an enterprise stream"), null)
  assert.equal(titlePhase("Enterprise ENT-0b: not a phase title"), null)
})

test("an untitled pull request may not touch what only a phase creates", () => {
  assert.deepEqual(
    untitledViolations(table(), [
      "src/desktop/app.tsx",
      "crates/nessa-issues/src/infrastructure/store.rs",
    ]),
    [],
  )
  assert.match(
    untitledViolations(table(), ["crates/nessa-deployment/src/application/lease.rs"])[0],
    /adds files only P2-2 creates; start its title with "P2-2: "/,
  )
  const finished = table()
  finished.phases["P2-2"].done = true
  assert.deepEqual(
    untitledViolations(finished, ["crates/nessa-deployment/src/application/lease.rs"]),
    [],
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
  assert.deepEqual(
    inventoryHits(
      "crates/nessa-x/src/infrastructure/pool.rs",
      fixture("store-postgres.rs"),
    ),
    ["store"],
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
  const gone = (path) => path !== "crates/nessa-session-store/src/record.rs"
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

test("a step names its file: a stress-steps module, or a path of its own", () => {
  assert.equal(
    stepPath("leaderKill"),
    "verification/desktop/scripts/stress-steps/leaderKill.mjs",
  )
  assert.equal(
    stepPath("two-replica"),
    "verification/eval/enterprise/stories/pair-leader-zombie.ts",
  )
  assert.equal(
    stepPath("enterprise-chaos"),
    "verification/eval/enterprise/stories/enterprise-chaos-under-faults.ts",
  )
  for (const inherited of ["constructor", "toString", "__proto__"])
    assert.equal(
      stepPath(inherited),
      `verification/desktop/scripts/stress-steps/${inherited}.mjs`,
    )
})

test("a step named like an inherited property is still checked for its file", () => {
  const inherited = table()
  inherited.phases["P2-3"].stress = ["constructor", "toString", "__proto__"]
  assert.equal(stressViolations(inherited, "P2-3", () => false).length, 3)
})

test("a done phase names no placeholder step, and every phase says whether it is done", () => {
  const steps = {
    issue: fixture("placeholder-step.mjs"),
    leaderKill: fixture("built-step.mjs"),
  }
  const read = (step) => steps[step] ?? null
  assert.deepEqual(doneViolations(table(), read), [])
  const done = table()
  done.phases["P2-3"].done = true
  assert.deepEqual(doneViolations(done, read), [
    "P2-3: done, but stress step issue is still a placeholder (verification/desktop/scripts/stress-steps/issue.mjs)",
  ])
  done.phases["P2-3"].done = false
  done.phases["P2-2"].done = true
  assert.deepEqual(doneViolations(done, read), [])
  done.phases["P2-2"].stress = ["leaderKill", "restart"]
  assert.deepEqual(doneViolations(done, read), [
    "P2-2: done, but stress step restart does not exist",
  ])
  done.phases["P2-0"].done = true
  assert.equal(doneViolations(done, read).length, 1)
  delete done.phases["P2-1"].done
  assert.match(doneViolations(done, read)[0], /P2-1: "done" must be true or false/)
  assert.ok(PLACEHOLDER.test('export const placeholder = "P2-H"\n'))
})

test("the outcome page is rendered from the table", () => {
  const page = renderOutcomes(table())
  assert.match(
    page,
    /\| S10 \| Issue store \| `crates\/nessa-issues\/src\/infrastructure\/store.rs` \| Port `IssueStore`, P2-3 \|/,
  )
})

test("the repository's table, outcomes and code agree", () => {
  const root = fileURLToPath(new URL("../..", import.meta.url))
  assert.deepEqual(treeChecks(root).failures, [])
})
