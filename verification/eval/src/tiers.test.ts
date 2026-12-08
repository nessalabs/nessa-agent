import assert from "node:assert/strict"
import { readFileSync } from "node:fs"
import { join } from "node:path"
import { describe, test } from "node:test"
import { evalRoot, repoRoot } from "./capabilities.ts"
import { AREAS } from "./layout.ts"
import { areaPlans, EVAL_HEADROOM_MINUTES, matrix, parseAreaPlan } from "./tiers.ts"

describe("tier matrix", () => {
  test("every area folder has a ci.json and a reach.json that parse", () => {
    assert.deepEqual(
      areaPlans().map((plan) => plan.area),
      [...AREAS].sort(),
    )
    for (const area of AREAS) {
      const reach = JSON.parse(readFileSync(join(evalRoot, area, "reach.json"), "utf8"))
      assert.equal(reach.area, area)
      assert.ok(Array.isArray(reach.crates) && Array.isArray(reach.paths))
    }
  })

  test("full expands engines and shards, and carries the area's budget", () => {
    const plan = parseAreaPlan(
      JSON.stringify({
        area: "desktop",
        budgetMinutes: { full: 40 },
        tiers: {
          full: { profile: "default", engines: ["chromium", "webkit"], shards: 2 },
        },
      }),
      "inline",
    )
    assert.deepEqual(
      matrix([plan], "full").include.map(
        (entry) => `${entry.engine} ${entry.shard} ${entry.budgetMinutes}`,
      ),
      ["chromium 1/2 40", "chromium 2/2 40", "webkit 1/2 40", "webkit 2/2 40"],
    )
    assert.ok(
      matrix([plan], "full").include.every(
        (entry) => entry.timeoutMinutes === 40 + EVAL_HEADROOM_MINUTES,
      ),
    )
  })

  test("negative control: an area without the tier adds no entry", () => {
    const plan = parseAreaPlan(
      JSON.stringify({
        area: "issues",
        budgetMinutes: { pr: 8 },
        tiers: { pr: { profile: "quiet" } },
      }),
      "inline",
    )
    assert.deepEqual(matrix([plan], "nightly").include, [])
    assert.equal(matrix([plan], "pr").include.length, 1)
  })

  test("an unknown area, an unknown tier or a tier without a profile is refused", () => {
    assert.throws(() => parseAreaPlan(JSON.stringify({ area: "apps" }), "inline"), /area/)
    assert.throws(
      () => parseAreaPlan(JSON.stringify({ area: "turns", tier: {} }), "inline"),
      /"tiers" must be an object/,
    )
    assert.throws(
      () => parseAreaPlan(JSON.stringify({ area: "turns", tiers: [] }), "inline"),
      /"tiers" must be an object/,
    )
    assert.throws(
      () =>
        parseAreaPlan(
          JSON.stringify({ area: "turns", tiers: { weekly: { profile: "quiet" } } }),
          "inline",
        ),
      /unknown tier/,
    )
    assert.throws(
      () => parseAreaPlan(JSON.stringify({ area: "turns", tiers: { pr: {} } }), "inline"),
      /needs a profile/,
    )
  })

  test("a tier without a budget, an unknown engine or a bad shard count is refused", () => {
    const tier =
      (plan: object, budgetMinutes: object = { pr: 8 }) =>
      () =>
        parseAreaPlan(
          JSON.stringify({ area: "turns", budgetMinutes, tiers: { pr: plan } }),
          "inline",
        )
    assert.throws(tier({ profile: "quiet" }, {}), /needs budgetMinutes\.pr/)
    assert.throws(tier({ profile: "quiet", engines: ["firefox"] }), /engines/)
    assert.throws(tier({ profile: "quiet", shards: 0 }), /shards/)
    assert.throws(tier({ profile: "quiet", only: ["perf"] }), /only takes/)
    assert.throws(tier({ profile: "quiet", retries: 2 }), /unknown field retries/)
    assert.doesNotThrow(tier({ profile: "quiet", engines: ["webkit"], shards: 2 }))
  })

  test("the pr tier step in local-auth.yml runs on pull requests, within the pr budgets and headroom", () => {
    const workflow = readFileSync(
      join(repoRoot, ".github/workflows/local-auth.yml"),
      "utf8",
    )
    const at = workflow.indexOf("- name: Run the eval pr tier\n")
    assert.ok(at > 0, "local-auth.yml runs the eval pr tier")
    const step = workflow.slice(at, workflow.indexOf("\n      - ", at + 1))
    const job =
      workflow
        .slice(0, at)
        .split(/\n {2}(?=[\w-]+:\n)/)
        .at(-1) ?? ""
    const bound = Number(/timeout-minutes: (\d+)/.exec(step)?.[1])
    const budgets = areaPlans().reduce(
      (sum, plan) => sum + (plan.budgetMinutes.pr ?? 0),
      0,
    )
    assert.ok(
      bound >= budgets + EVAL_HEADROOM_MINUTES,
      `${bound} < ${budgets} + headroom`,
    )
    assert.match(step, /--changed-from "origin\/\$\{GITHUB_BASE_REF:-main\}"/)
    assert.match(step, /--out "\$STRESS_EVIDENCE\/eval-pr"/)
    assert.match(job, /Fetch the base branch for the eval pr tier/)
    assert.match(job, /^conversation-checks:\n/)
    assert.doesNotMatch(job.split("\n    steps:")[0], /outputs\.stress\b/)
    assert.doesNotMatch(step, /matrix\.shard/)
  })

  test("the command prints the matrix the workflow reads", async () => {
    const { spawnSync } = await import("node:child_process")
    const printed = spawnSync(
      process.execPath,
      [join(evalRoot, "src/tiers.ts"), "--tier", "full"],
      { encoding: "utf8" },
    )
    assert.equal(printed.status, 0, printed.stderr)
    assert.deepEqual(JSON.parse(printed.stdout), matrix(areaPlans(), "full"))
  })
})
