import assert from "node:assert/strict"
import { readFileSync } from "node:fs"
import { join } from "node:path"
import { describe, test } from "node:test"
import { evalRoot, repoRoot } from "./capabilities.ts"
import { AREAS, isTier, type Tier } from "./layout.ts"
import {
  areaPlans,
  EVAL_HEADROOM_MINUTES,
  matrix,
  matrixOf,
  parseAreaPlan,
} from "./tiers.ts"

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
        checkMinutes: { full: 5 },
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
        checkMinutes: { pr: 2 },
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
      (
        plan: object,
        budgetMinutes: object = { pr: 8 },
        checkMinutes: object = { pr: 2 },
      ) =>
      () =>
        parseAreaPlan(
          JSON.stringify({
            area: "turns",
            budgetMinutes,
            checkMinutes,
            tiers: { pr: plan },
          }),
          "inline",
        )
    assert.throws(tier({ profile: "quiet" }, {}), /needs budgetMinutes\.pr/)
    assert.throws(tier({ profile: "quiet" }, { pr: 8 }, {}), /needs checkMinutes\.pr/)
    assert.throws(
      tier({ profile: "quiet" }, { pr: 8 }, { pr: 0 }),
      /checkMinutes\.pr must be/,
    )
    assert.throws(
      tier({ profile: "quiet" }, { pr: 8 }, { pr: 9 }),
      /checkMinutes\.pr is longer than budgetMinutes\.pr/,
    )
    assert.throws(tier({ profile: "quiet", engines: ["firefox"] }), /engines/)
    assert.throws(tier({ profile: "quiet", shards: 0 }), /shards/)
    assert.throws(tier({ profile: "quiet", only: ["perf"] }), /only takes/)
    assert.throws(tier({ profile: "quiet", retries: 2 }), /unknown field retries/)
    assert.doesNotThrow(tier({ profile: "quiet", engines: ["webkit"], shards: 2 }))
  })

  test("a tier's requires names registry capabilities, defaults to none, and rides in the matrix", () => {
    const tier = (plan: object) =>
      parseAreaPlan(
        JSON.stringify({
          area: "turns",
          budgetMinutes: { pr: 8 },
          checkMinutes: { pr: 2 },
          tiers: { pr: plan },
        }),
        "inline",
      )
    assert.deepEqual(tier({ profile: "quiet" }).tiers.pr?.requires, [])
    const plan = tier({ profile: "quiet", requires: ["world.local", "records.read"] })
    assert.deepEqual(plan.tiers.pr?.requires, ["world.local", "records.read"])
    assert.deepEqual(matrix([plan], "pr").include[0]?.requires, [
      "world.local",
      "records.read",
    ])
    assert.throws(
      () => tier({ profile: "quiet", requires: ["world.moon"] }),
      /requires world\.moon, which is not a capability/,
    )
    assert.throws(
      () => tier({ profile: "quiet", requires: "world.local" }),
      /must be a list of capabilities/,
    )
    assert.throws(
      () => tier({ profile: "quiet", requires: ["world.local", "world.local"] }),
      /a capability twice/,
    )
    assert.throws(
      () => tier({ profile: "quiet", requires: ["toString"] }),
      /not a capability/,
    )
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
    assert.match(job, /^evals:\n/)
    assert.doesNotMatch(job.split("\n    steps:")[0], /outputs\.stress\b/)
    const shards = /^ {8}shard: \[([\d, ]+)\]$/m.exec(job)?.[1].split(", ")
    assert.deepEqual(shards, ["1", "2", "3", "4", "5", "6", "7", "8"])
    assert.ok(step.includes(`--shard "\${{ matrix.shard }}/${shards?.length}"`))
  })

  test("every tier a ci.json declares has a trigger, and every eval.yml schedule runs a tier", () => {
    const workflow = readFileSync(join(repoRoot, ".github/workflows/eval.yml"), "utf8")
    const rows = [...workflow.matchAll(/^ {12}"(\w+)\|([^"]*)"\) tiers="([^"]*)" ;;$/gm)]
    const fixed = rows.filter(([, , , tiers]) => !tiers.startsWith("$"))
    const triggered = new Set<string>(["pr"])
    for (const [, , , tiers] of fixed)
      for (const tier of tiers.split(",")) triggered.add(tier)
    assert.ok([...triggered].every(isTier), [...triggered].join(" "))
    const declared = new Set<Tier>(
      areaPlans().flatMap((plan) => Object.keys(plan.tiers) as Tier[]),
    )
    assert.deepEqual(
      [...declared].filter((tier) => !triggered.has(tier)),
      [],
    )
    const crons = [...workflow.matchAll(/^ {4}- cron: "([^"]+)"$/gm)].map(
      (each) => each[1],
    )
    assert.deepEqual(
      crons.sort(),
      fixed
        .filter(([, event]) => event === "schedule")
        .map(([, , cron]) => cron)
        .sort(),
    )
    assert.ok(rows.some(([, event, , tiers]) => event === "push" && tiers === "merge"))
    assert.match(workflow, /--tier "\$TIERS"/)
    assert.match(workflow, /uses: \.\/\.github\/actions\/eval-world/)
  })

  test("the pr tier and every other tier set up the same world through one action", () => {
    const action = readFileSync(
      join(repoRoot, ".github/actions/eval-world/action.yml"),
      "utf8",
    )
    const localAuth = readFileSync(
      join(repoRoot, ".github/workflows/local-auth.yml"),
      "utf8",
    )
    const checks = localAuth.slice(
      localAuth.indexOf("\n  evals:\n"),
      localAuth.indexOf("- name: Run the eval pr tier"),
    )
    assert.match(checks, /uses: \.\/\.github\/actions\/eval-world/)
    assert.doesNotMatch(checks, /cargo build -p nessa-server/)
    assert.match(
      action,
      /cargo build -p nessa-server --features nessa-server\/terminals -p nessa-mcp/,
    )
    assert.match(
      action,
      /shared-key: eval-programs\n\s+save-if: \$\{\{ github\.ref == 'refs\/heads\/main' && inputs\.save-cache == 'true' \}\}/,
    )
  })

  test("several tiers make one matrix, in the order given", () => {
    const plans = areaPlans()
    assert.deepEqual(matrixOf(plans, ["nightly", "chaos"]).include, [
      ...matrix(plans, "nightly").include,
      ...matrix(plans, "chaos").include,
    ])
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
    const both = spawnSync(
      process.execPath,
      [join(evalRoot, "src/tiers.ts"), "--tier", "nightly,chaos"],
      { encoding: "utf8" },
    )
    assert.equal(both.status, 0, both.stderr)
    assert.deepEqual(JSON.parse(both.stdout), matrixOf(areaPlans(), ["nightly", "chaos"]))
    const wrong = spawnSync(
      process.execPath,
      [join(evalRoot, "src/tiers.ts"), "--tier", "full,weekly"],
      { encoding: "utf8" },
    )
    assert.equal(wrong.status, 2)
  })
})
