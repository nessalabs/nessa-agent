import assert from "node:assert/strict"
import { readFileSync } from "node:fs"
import { join } from "node:path"
import { describe, test } from "node:test"
import { evalRoot } from "./capabilities.ts"
import { AREAS } from "./layout.ts"
import { areaPlans, matrix, parseAreaPlan } from "./tiers.ts"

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
  })

  test("negative control: an area without the tier adds no entry", () => {
    const plan = parseAreaPlan(
      JSON.stringify({ area: "issues", tiers: { pr: { profile: "quiet" } } }),
      "inline",
    )
    assert.deepEqual(matrix([plan], "nightly").include, [])
    assert.equal(matrix([plan], "pr").include.length, 1)
  })

  test("an unknown area, an unknown tier or a tier without a profile is refused", () => {
    assert.throws(() => parseAreaPlan(JSON.stringify({ area: "apps" }), "inline"), /area/)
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
