import assert from "node:assert/strict"
import { mkdtempSync, rmSync, writeFileSync, mkdirSync } from "node:fs"
import { tmpdir } from "node:os"
import { join, relative, sep } from "node:path"
import { after, describe, test } from "node:test"
import type { Capability, Invariant } from "./api.ts"
import { systemCapabilityEnv } from "./capabilities.ts"
import { isRetriedPass } from "./junit.ts"
import { modelRun } from "./model-run.ts"
import { systemProcesses } from "./process.ts"
import {
  discover,
  inShard,
  parseRunArgs,
  parseShard,
  plan,
  runChecks,
  type LoadedCheck,
} from "./run.ts"
import { story, type StartWorld } from "./story.ts"
import { realTimer } from "./time.ts"
import { startWorld } from "./world.ts"

const worldless = process.platform === "win32" && "the world runs on Linux and macOS"

const root = mkdtempSync(join(tmpdir(), "nessa-eval-run-"))
after(() => rmSync(root, { recursive: true, force: true }))

const start: StartWorld = (options) =>
  startWorld(options, {
    processes: systemProcesses(),
    timer: realTimer(),
    capabilities: systemCapabilityEnv(),
  })

const passing = story(
  { rule: "EVAL-001", scenario: "it-passes", needs: ["clock.real"] },
  async () => {},
)
const needsAgent = story(
  { rule: "EVAL-002", scenario: "needs-an-agent", needs: ["agent.modelClient"] },
  async () => {},
)
const model = modelRun({
  name: "model",
  rules: ["EVAL-003"],
  needs: [],
  actions: [{ name: "noop", run: async () => {} }],
  invariants: [],
  envelope: { faults: [] },
  steps: 1,
})

const entries: readonly LoadedCheck[] = [
  { area: "turns", path: join(root, "turns/stories/a.ts"), check: passing },
  { area: "issues", path: join(root, "issues/stories/b.ts"), check: needsAgent },
  { area: "issues", path: join(root, "issues/stories/c.ts"), check: model },
]

const local = (path: string) => `/${relative(root, path).split(sep).join("/")}`

const present = (absent: readonly Capability[]) => (capability: Capability) =>
  !absent.includes(capability)

describe("runner", () => {
  test("arguments: shard, tier, seed and only", () => {
    assert.deepEqual(parseShard("2/3"), { index: 2, count: 3 })
    assert.throws(() => parseShard("4/3"), /--shard/)
    const options = parseRunArgs([
      "--only",
      "EVAL-001",
      "--only",
      "issues",
      "--tier",
      "pr",
      "--seed",
      "9",
      "--shard",
      "1/2",
    ])
    assert.deepEqual(
      [options.only, options.tier, options.seed, options.shard],
      [["EVAL-001", "issues"], "pr", 9, { index: 1, count: 2 }],
    )
    assert.throws(() => parseRunArgs(["--tier", "weekly"]), /unknown tier/)
  })

  test("discovers area stories and nothing else", () => {
    for (const area of ["turns", "src"])
      mkdirSync(join(root, area, "stories"), { recursive: true })
    writeFileSync(join(root, "turns/stories/one.ts"), "")
    writeFileSync(join(root, "turns/stories/one.test.ts"), "")
    writeFileSync(join(root, "turns/stories/notes.md"), "")
    assert.deepEqual(
      discover(root).map((file) => [file.area, local(file.path)]),
      [["turns", "/turns/stories/one.ts"]],
    )
  })

  test("--only takes a rule, an area or a file", () => {
    const base = parseRunArgs(["--seed", "1"])
    const chosen = (only: string[]) =>
      plan(entries, { ...base, only }, root).map((entry) => local(entry.path))
    assert.deepEqual(chosen(["EVAL-001"]), ["/turns/stories/a.ts"])
    assert.deepEqual(chosen(["issues"]), ["/issues/stories/b.ts", "/issues/stories/c.ts"])
    assert.deepEqual(chosen(["c.ts"]), ["/issues/stories/c.ts"])
  })

  test("--tier keeps what the area's ci.json runs in that tier, with its profile", () => {
    for (const [area, tiers] of [
      ["turns", { pr: { profile: "quiet", only: ["stories"] } }],
      [
        "issues",
        { pr: { profile: "quiet", only: ["modelRuns"] }, chaos: { profile: "brutal" } },
      ],
    ] as const) {
      mkdirSync(join(root, area), { recursive: true })
      writeFileSync(join(root, area, "ci.json"), JSON.stringify({ area, tiers }))
    }
    const base = parseRunArgs(["--seed", "1"])
    const pr = plan(entries, { ...base, tier: "pr" }, root)
    assert.deepEqual(
      pr.map((entry) => [local(entry.path), entry.profile]),
      [
        ["/turns/stories/a.ts", "quiet"],
        ["/issues/stories/c.ts", "quiet"],
      ],
    )
    const chaosTier = plan(entries, { ...base, tier: "chaos" }, root)
    assert.deepEqual(
      chaosTier.map((entry) => entry.profile),
      ["brutal", "brutal"],
    )
  })

  test("shards split the list without overlap", () => {
    const items = [1, 2, 3, 4, 5]
    assert.deepEqual(
      [inShard(items, { index: 1, count: 2 }), inShard(items, { index: 2, count: 2 })],
      [
        [1, 3, 5],
        [2, 4],
      ],
    )
  })

  test(
    "capabilities are checked first: a missing one is not reached and starts no world",
    { skip: worldless },
    async () => {
      let worlds = 0
      const counting: StartWorld = (options) => {
        worlds += 1
        return start(options)
      }
      const base = parseRunArgs(["--seed", "1"])
      const cases = await runChecks(plan(entries, base, root), base, {
        present: present(["agent.modelClient"]),
        start: counting,
        seconds: () => 0,
      })
      assert.deepEqual(
        cases.map((entry) => [entry.rule, entry.kind, entry.result.status]),
        [
          ["EVAL-001", "test", "passed"],
          ["EVAL-002", "test", "notReached"],
        ],
      )
      assert.deepEqual(cases[1].result, {
        status: "notReached",
        missing: ["agent.modelClient"],
      })
      assert.equal(worlds, 2)
    },
  )

  test(
    "a pass that needed a retry is a pass marked retried; negative control: without retries it fails",
    { skip: worldless },
    async () => {
      const flaky = () => {
        let attempts = 0
        return story({ rule: "EVAL-004", scenario: "flaky", needs: [] }, async () => {
          attempts += 1
          if (attempts === 1) throw new Error("first attempt fails")
        })
      }
      const once = parseRunArgs(["--seed", "1"])
      const retried = parseRunArgs(["--seed", "1", "--retries", "1"])
      const dependencies = { present: present([]), start, seconds: () => 0 }
      const entry = (check: ReturnType<typeof flaky>) => [
        { area: "turns", path: join(root, "f.ts"), check, profile: "quiet" as const },
      ]
      const [failed] = await runChecks(entry(flaky()), once, dependencies)
      assert.equal(failed.result.status, "failed")
      const [again] = await runChecks(entry(flaky()), retried, dependencies)
      assert.deepEqual(again.result, { status: "passed", retried: true })
      assert.ok(isRetriedPass(again.result))
    },
  )

  test(
    "a model run retried marks only the cases that failed on an earlier attempt",
    { skip: worldless },
    async () => {
      let attempts = 0
      const holds = (name: string, check: () => boolean): Invariant => ({
        name,
        rule: "EVAL-005",
        records: [],
        faults: [],
        control: { name: `${name}-control`, plant: (snapshot) => snapshot },
        check: () => (check() ? { holds: true } : { holds: false, why: "first attempt" }),
      })
      const run = modelRun({
        name: "retried",
        rules: ["EVAL-005"],
        needs: [],
        actions: [
          {
            name: "count",
            run: async () => {
              attempts += 1
            },
          },
        ],
        invariants: [holds("steady", () => true), holds("flaky", () => attempts > 1)],
        envelope: { faults: [] },
        steps: 1,
      })
      const cases = await runChecks(
        [{ area: "turns", path: join(root, "m.ts"), check: run, profile: "quiet" }],
        parseRunArgs(["--seed", "1", "--retries", "1"]),
        { present: present([]), start, seconds: () => 0 },
      )
      const results = Object.fromEntries(
        cases.map((entry) => [entry.scenario, entry.result]),
      )
      assert.equal(attempts, 2)
      assert.deepEqual(results.steady, { status: "passed" })
      assert.deepEqual(results.flaky, { status: "passed", retried: true })
    },
  )
})
