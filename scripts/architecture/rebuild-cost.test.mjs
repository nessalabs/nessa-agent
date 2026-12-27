import assert from "node:assert/strict"
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import test from "node:test"
import {
  crateSizes,
  rebuildBudgetFailures as budgetFailures,
  rebuildCosts,
  rebuildReport,
} from "./rebuild-cost.mjs"

const crate = (name, ...needs) => ({
  name,
  dependencies: needs.map((dep) => (typeof dep === "string" ? { name: dep } : dep)),
})

const packages = [
  crate("base"),
  crate("left", "base", "serde"),
  crate("right", "base", { name: "left", kind: "dev" }),
  crate("made", { name: "right", kind: "build" }),
  crate("top", "left", "right"),
]
const sizes = new Map([
  ["base", 1],
  ["left", 10],
  ["right", 100],
  ["made", 1000],
  ["top", 10000],
])
const costs = rebuildCosts(packages, sizes)

const placed = new Set([...sizes.keys(), "later"])
const rebuildBudgetFailures = (of, budgets) => budgetFailures(of, budgets, placed)

const limit = (changes = {}) => ({
  edit: "the base",
  crate: "base",
  most: 11111,
  goal: { crate: "base", most: 1, piece: "A" },
  ...changes,
})

test("[REBUILD-001] an edit costs the crate and all that reach it, each once, without tests", () => {
  const lent = { name: "base", kind: null, optional: true }
  const withFeatures = (features) =>
    rebuildCosts(
      [crate("base"), { ...crate("user", lent), features }],
      new Map([
        ["base", 1],
        ["user", 5],
      ]),
    )
  assert.equal(withFeatures({ "test-support": ["dep:base"] }).get("base").lines, 1)
  assert.equal(withFeatures({ fast: ["dep:base"] }).get("base").lines, 6)
  assert.deepEqual(Object.fromEntries(costs), {
    base: { own: 1, dependents: 4, lines: 11111 },
    left: { own: 10, dependents: 1, lines: 10010 },
    right: { own: 100, dependents: 2, lines: 11100 },
    made: { own: 1000, dependents: 0, lines: 1000 },
    top: { own: 10000, dependents: 0, lines: 10000 },
  })
})

test("[REBUILD-001] a crate's size is the lines of Rust under src", () => {
  const folder = mkdtempSync(join(tmpdir(), "rebuild-cost-"))
  try {
    mkdirSync(join(folder, "a/src/inner"), { recursive: true })
    mkdirSync(join(folder, "a/tests"))
    mkdirSync(join(folder, "b"))
    writeFileSync(join(folder, "a/src/lib.rs"), "one\ntwo\n")
    writeFileSync(join(folder, "a/src/inner/mod.rs"), "one\ntwo\nthree")
    writeFileSync(join(folder, "a/src/empty.rs"), "")
    writeFileSync(join(folder, "a/src/notes.md"), "one\n")
    writeFileSync(join(folder, "a/tests/it.rs"), "one\n")
    const at = (name) => ({ name, manifest_path: join(folder, name, "Cargo.toml") })
    assert.deepEqual(
      [...crateSizes([at("a"), at("b")])],
      [
        ["a", 5],
        ["b", 0],
      ],
    )
  } finally {
    rmSync(folder, { recursive: true })
  }
})

test("[REBUILD-002] a crate at its limit passes and one line over it fails", () => {
  assert.deepEqual(rebuildBudgetFailures(costs, [limit()]), [])
  const [failure, ...rest] = rebuildBudgetFailures(costs, [limit({ most: 11110 })])
  assert.deepEqual(rest, [])
  assert.match(failure, /11,111 lines again, over its limit of 11,110/)
  assert.match(failure, /just rebuild-cost base/)
})

test("[REBUILD-003] a limit moves to the crate the code moved to", () => {
  const goal = { crate: "right", most: 1, piece: "A" }
  const filled = rebuildCosts(packages, new Map(sizes).set("right", 101))
  assert.deepEqual(rebuildBudgetFailures(costs, [limit({ goal })]), [])
  const [failure] = rebuildBudgetFailures(filled, [limit({ goal })])
  assert.match(failure, /"the base" now happens in right/)
  const stays = limit({ crate: "right", most: 11101, goal: { ...goal, crate: "right" } })
  assert.deepEqual(rebuildBudgetFailures(filled, [stays]), [])
  const waiting = limit({ goal: { ...goal, crate: "later" } })
  assert.deepEqual(rebuildBudgetFailures(costs, [waiting]), [])
  const [gone] = rebuildBudgetFailures(costs, [
    limit({ crate: "gone", goal: waiting.goal }),
  ])
  assert.match(gone, /gone, which is not a crate here/)
})

test("[REBUILD-002] a crate over several limits is told once, with the lowest", () => {
  const limits = [limit({ most: 5 }), limit({ most: 9, edit: "its docs" }), limit()]
  const [failure, ...rest] = rebuildBudgetFailures(costs, limits)
  assert.deepEqual(rest, [])
  assert.match(failure, /\(the base; its docs\).*over its limit of 5\./)
})

test("[REBUILD-002] a limit that cannot be compared fails", () => {
  const goal = limit().goal
  for (const wrong of [
    { most: undefined },
    { most: "602,000" },
    { most: 0 },
    { goal: { ...goal, most: undefined } },
  ]) {
    const failures = rebuildBudgetFailures(costs, [limit(wrong)])
    assert.equal(failures.length, 1)
    assert.match(failures[0], /as whole numbers of lines/)
  }
  const [misspelled] = rebuildBudgetFailures(costs, [
    limit({ goal: { ...goal, crate: "bsae" } }),
  ])
  assert.match(misspelled, /names bsae, which has no layer/)
  assert.match(rebuildBudgetFailures(costs, [])[0], /has no limits/)
})

test("[REBUILD-004] the report shows each crate asked for beside its limit and goal", () => {
  const all = rebuildReport(costs, [limit()], [])
  assert.match(all, /11,111 +1 +4 {2}base/)
  assert.match(all, /11,111 +11,111 +1 {2}the base/)
  assert.ok(all.indexOf("  base") < all.indexOf("  made"))
  const one = rebuildReport(costs, [limit()], ["left"])
  assert.match(one, /left/)
  assert.doesNotMatch(one, /base/)
  assert.throws(() => rebuildReport(costs, [], ["lfet"]), /not a crate here: lfet/)
})

test("[REBUILD-005] ratchetBudgets adds rounded headroom without lowering existing limits", async () => {
  const { ratchetBudgets } = await import("./rebuild-cost.mjs")
  const ratcheted = ratchetBudgets(
    costs,
    [limit({ most: 11111 }), limit({ crate: "made", most: 5000 })],
    { headroom: 0.05, step: 1000 },
  )
  assert.equal(ratcheted[0].most, 12000)
  assert.equal(ratcheted[1].most, 5000)
})
