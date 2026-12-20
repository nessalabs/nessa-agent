import assert from "node:assert/strict"
import test from "node:test"
import { fileURLToPath } from "node:url"

import { buildSteps, buildTestPlan, parseArgs } from "./just-test.mjs"

const ROOT = fileURLToPath(new URL("..", import.meta.url))

test("parseArgs defaults to changed and parses flags", () => {
  assert.deepEqual(parseArgs([]), {
    command: "changed",
    base: null,
    all: false,
    json: false,
    files: null,
  })
  assert.deepEqual(parseArgs(["plan", "--json", "--base", "main"]), {
    command: "plan",
    base: "main",
    all: false,
    json: true,
    files: null,
  })
  assert.deepEqual(parseArgs(["unit", "--files", "a.rs", "b.ts"]), {
    command: "unit",
    base: null,
    all: false,
    json: false,
    files: ["a.rs", "b.ts"],
  })
  assert.throws(() => parseArgs(["bogus"]), /unknown subcommand/)
  assert.throws(() => parseArgs(["plan", "--base"]), /--base requires/)
})

test("buildTestPlan marks markdown-only diffs as docsOnly", () => {
  const plan = buildTestPlan(["AGENTS.md", "CODING_STANDARDS.md"], ROOT)
  assert.equal(plan.docsOnly, true)
  assert.deepEqual(plan.rust.packages, [])
  assert.equal(plan.ts.mode, "related")
  assert.deepEqual(plan.ts.relatedFiles, [])
  assert.deepEqual(plan.spec.kaniCrates, [])
  assert.equal(plan.spec.models, false)

  assert.deepEqual(buildSteps("unit", plan), [])
  const ciSteps = buildSteps("ci", plan).map((s) => s.name)
  assert.deepEqual(ciSteps, ["architecture", "docs-only-test"])
})

test("buildTestPlan scopes a single core crate to its reverse dependents and Kani crate", () => {
  const plan = buildTestPlan(["crates/nessa-egress-core/src/lib.rs"], ROOT)
  assert.equal(plan.docsOnly, false)
  assert.ok(plan.rust.packages.includes("nessa-egress-core"))
  assert.ok(plan.spec.kaniCrates.includes("nessa-egress-core"))
  assert.equal(plan.ts.mode, "related")
  assert.deepEqual(plan.ts.relatedFiles, [])

  const unitSteps = buildSteps("unit", plan)
  assert.equal(unitSteps.length, 1)
  assert.deepEqual(unitSteps[0].args, ["test", "-p", "nessa-egress-core"])

  const changedSteps = buildSteps("changed", plan)
  assert.ok(changedSteps[0].args.includes("nessa-egress-core"))
  assert.ok(changedSteps[0].args.length > unitSteps[0].args.length)

  const kaniSteps = buildSteps("kani", plan)
  assert.equal(kaniSteps.length, 1)
  assert.deepEqual(kaniSteps[0].args, ["kani", "-p", "nessa-egress-core"])
})

test("buildTestPlan scopes a single TS model file to vitest related only", () => {
  const plan = buildTestPlan(["src/desktop/model/check-reachable.ts"], ROOT)
  assert.equal(plan.docsOnly, false)
  assert.deepEqual(plan.rust.packages, [])
  assert.equal(plan.ts.mode, "related")
  assert.ok(plan.ts.relatedFiles.includes("src/desktop/model/check-reachable.ts"))
  assert.deepEqual(plan.spec.kaniCrates, [])

  const unitSteps = buildSteps("unit", plan)
  assert.equal(unitSteps.length, 1)
  assert.equal(unitSteps[0].cmd, "pnpm")
  assert.ok(unitSteps[0].args.includes("vitest"))
  assert.ok(unitSteps[0].args.includes("related"))
})

test("buildSteps for all delegates to pnpm check", () => {
  const plan = buildTestPlan(["AGENTS.md"], ROOT, { all: true })
  const steps = buildSteps("all", plan)
  assert.deepEqual(steps, [{ name: "pnpm-check", cmd: "pnpm", args: ["check"] }])
})
