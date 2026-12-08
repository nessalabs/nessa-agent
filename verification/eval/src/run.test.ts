import assert from "node:assert/strict"
import { mkdtempSync, readFileSync, rmSync, writeFileSync, mkdirSync } from "node:fs"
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
  finalCases,
  inShard,
  main,
  parseRunArgs,
  parseShard,
  plan,
  runChecks,
  unmatchedOnly,
  writeReceipts,
  type LoadedCheck,
  type Planned,
} from "./run.ts"
import { story, type StartWorld } from "./story.ts"
import { realTimer } from "./time.ts"
import { type OwnedWorld, startWorld } from "./world.ts"

const worldless = process.platform === "win32" && "the world runs on Linux and macOS"

const root = mkdtempSync(join(tmpdir(), "nessa-eval-run-"))
after(() => rmSync(root, { recursive: true, force: true }))

const start: StartWorld = (options) =>
  startWorld(options, {
    processes: systemProcesses(),
    timer: realTimer(),
    capabilities: systemCapabilityEnv(),
  })

const sleep = realTimer().sleep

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

  test("negative control: --only an area never matches another area's path", () => {
    const base = parseRunArgs(["--seed", "1"])
    const named = [
      ...entries,
      { area: "turns", path: join(root, "turns/stories/issues-link.ts"), check: passing },
    ]
    assert.deepEqual(
      plan(named, { ...base, only: ["issues"] }, root).map((entry) => entry.area),
      ["issues", "issues"],
    )
    assert.deepEqual(plan(named, { ...base, only: ["stories"] }, root), [])
  })

  test("--engine keeps checks without a window and the window checks of that engine", () => {
    const window = (engine: "chromium" | "webkit") =>
      story(
        {
          rule: "EVAL-007",
          scenario: `on-${engine}`,
          needs: [`world.window.${engine}`],
        },
        async () => {},
      )
    const named: readonly LoadedCheck[] = [
      ...entries,
      {
        area: "desktop",
        path: join(root, "desktop/stories/c.ts"),
        check: window("chromium"),
      },
      {
        area: "desktop",
        path: join(root, "desktop/stories/w.ts"),
        check: window("webkit"),
      },
    ]
    const on = (engine?: string) =>
      plan(
        named,
        parseRunArgs(["--seed", "1", ...(engine ? ["--engine", engine] : [])]),
        root,
      ).map((entry) => local(entry.path))
    assert.deepEqual(
      on(),
      named.map((entry) => local(entry.path)),
    )
    assert.deepEqual(on("webkit"), [
      "/turns/stories/a.ts",
      "/issues/stories/b.ts",
      "/issues/stories/c.ts",
      "/desktop/stories/w.ts",
    ])
    assert.ok(!on("chromium").includes("/desktop/stories/w.ts"))
    assert.throws(() => parseRunArgs(["--engine", "firefox"]), /--engine/)
  })

  test("--changed-from: an area no change reaches is reported not reached, never dropped", async () => {
    const base = parseRunArgs(["--seed", "1", "--changed-from", "origin/main"])
    assert.equal(base.changedFrom, "origin/main")
    const planned = plan(entries, base, root, new Map([["turns", "a file"]]))
    assert.deepEqual(
      planned.map((entry) => [entry.area, entry.unreached]),
      [
        ["turns", undefined],
        ["issues", "area not changed"],
        ["issues", "area not changed"],
      ],
    )
    let worlds = 0
    const cases = await runChecks(planned.slice(1), base, {
      present: present([]),
      start: (options) => {
        worlds += 1
        return start(options)
      },
      seconds: () => 0,
      sleep,
    })
    assert.equal(worlds, 0)
    assert.deepEqual(
      cases.map((entry) => entry.result),
      [{ status: "notReached", missing: [], reason: "area not changed" }],
    )
  })

  test("past its budget an area starts no more checks, and the rest fail over budget", async () => {
    const clock = [0, 0, 7 * 60, 7 * 60, 9 * 60, 9 * 60]
    const budgeted: Planned[] = ["x", "y", "z"].map((name) => ({
      area: "issues",
      path: join(root, `issues/stories/${name}.ts`),
      check: needsAgent,
      profile: "quiet",
      budgetMinutes: 8,
    }))
    const cases = await runChecks(budgeted, parseRunArgs(["--seed", "1"]), {
      present: present(["agent.modelClient"]),
      start,
      seconds: () => clock.shift() ?? 9 * 60,
      sleep,
    })
    assert.deepEqual(
      cases.map((entry) => entry.result.status),
      ["notReached", "notReached", "failed"],
    )
    assert.match(
      cases[2].result.status === "failed" ? cases[2].result.message : "",
      /^over budget: issues had used 9\.0 of its 8 minutes/,
    )
  })

  test("a model run case that failed earlier and is absent from the last attempt still fails", () => {
    const failed = { status: "failed" as const, message: "broke at step 0" }
    const outcome = finalCases(
      [
        {
          rule: "EVAL-006",
          scenario: "held",
          title: "held",
          result: { status: "passed" },
        },
      ],
      [
        [
          { rule: "EVAL-006", scenario: "held", title: "held", result: failed },
          {
            rule: "EVAL-006",
            scenario: "first-only",
            title: "first-only",
            result: failed,
          },
        ],
      ],
    )
    assert.deepEqual(
      outcome.map((entry) => [entry.scenario, entry.result.status]),
      [
        ["held", "passed"],
        ["first-only", "failed"],
      ],
    )
    assert.deepEqual(outcome[0].result, { status: "passed", retried: true })
    assert.match(
      outcome[1].result.status === "failed" ? outcome[1].result.message : "",
      /not reached on the last: broke at step 0$/,
    )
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
      const budgetMinutes = Object.fromEntries(
        Object.keys(tiers).map((tier) => [tier, 8]),
      )
      writeFileSync(
        join(root, area, "ci.json"),
        JSON.stringify({ area, budgetMinutes, tiers }),
      )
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
        sleep,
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
      const dependencies = { present: present([]), start, seconds: () => 0, sleep }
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
        { present: present([]), start, seconds: () => 0, sleep },
      )
      const results = Object.fromEntries(
        cases.map((entry) => [entry.scenario, entry.result]),
      )
      assert.equal(attempts, 2)
      assert.deepEqual(results.steady, { status: "passed" })
      assert.deepEqual(results.flaky, { status: "passed", retried: true })
    },
  )

  test(
    "a model run scenario reached only on a failed earlier attempt is reported failed",
    { skip: worldless },
    async () => {
      let attempts = 0
      const run = modelRun({
        name: "first-only",
        rules: ["EVAL-006"],
        needs: [],
        actions: [
          {
            name: "reach-once",
            run: async () => {
              attempts += 1
              return attempts === 1
                ? { reached: [{ rule: "EVAL-006", scenario: "first-only" }] }
                : undefined
            },
          },
        ],
        invariants: [
          {
            name: "second-holds",
            rule: "EVAL-006",
            records: [],
            faults: [],
            control: { name: "second-holds-control", plant: (snapshot) => snapshot },
            check: () =>
              attempts > 1 ? { holds: true } : { holds: false, why: "first attempt" },
          },
        ],
        envelope: { faults: [] },
        steps: 1,
      })
      const cases = await runChecks(
        [{ area: "turns", path: join(root, "o.ts"), check: run, profile: "quiet" }],
        parseRunArgs(["--seed", "1", "--retries", "1"]),
        { present: present([]), start, seconds: () => 0, sleep },
      )
      assert.equal(attempts, 2)
      assert.deepEqual(
        cases.map((entry) => [entry.scenario, entry.result.status]),
        [
          ["second-holds", "passed"],
          ["first-only", "failed"],
        ],
      )
    },
  )
})

describe("a check that runs past its area's budget, and the receipts", () => {
  const stopped: string[] = []
  const fakeStart: StartWorld = async () =>
    ({
      stop: async () => {
        stopped.push("stopped")
        return { verdict: "pass", problems: [] }
      },
      person: () => {
        throw new Error("no people")
      },
    }) as unknown as OwnedWorld

  test("a running check is stopped at its area's remaining budget and fails over budget", async () => {
    const waits: number[] = []
    let reach = () => {}
    const deadlineSleep = (ms: number, abort?: AbortSignal) => {
      waits.push(ms)
      return new Promise<void>((resolve) => {
        reach = resolve
        abort?.addEventListener("abort", () => resolve(), { once: true })
      })
    }
    let told: AbortSignal | undefined
    const hangs = story(
      { rule: "EVAL-007", scenario: "hangs", needs: [] },
      async ({ abort }) => {
        told = abort
        reach()
        await new Promise(() => {})
      },
    )
    const quick = story(
      { rule: "EVAL-008", scenario: "quick", needs: [] },
      async () => {},
    )
    const clock = [0, 0, 3 * 60, 3 * 60, 3 * 60]
    const recorded: (readonly string[])[] = []
    const cases = await runChecks(
      [
        { area: "issues", path: join(root, "q.ts"), check: quick, budgetMinutes: 8 },
        { area: "issues", path: join(root, "h.ts"), check: hangs, budgetMinutes: 8 },
      ].map((entry) => ({ ...entry, profile: "quiet" as const })),
      parseRunArgs(["--seed", "1"]),
      {
        present: present([]),
        start: fakeStart,
        seconds: () => clock.shift() ?? 3 * 60,
        sleep: deadlineSleep,
        record: (sofar) => recorded.push(sofar.map((entry) => entry.result.status)),
      },
    )
    assert.deepEqual(waits, [8 * 60 * 1000, 5 * 60 * 1000])
    assert.deepEqual(recorded, [["passed"], ["passed", "failed"]])
    assert.deepEqual(
      [
        cases[1].result.status,
        cases[1].result.status === "failed" && cases[1].result.message,
      ],
      ["failed", "over budget: issues ran out of its 8 minutes while this check ran"],
    )
    assert.deepEqual(stopped, ["stopped", "stopped"])
    assert.deepEqual(
      [told?.aborted, told?.reason],
      [true, "over budget: issues ran out of its 8 minutes while this check ran"],
    )
  })

  test("receipts are rewritten whole, so what finished before a timeout is kept", () => {
    const out = join(root, "receipts")
    const one = {
      suite: "eval.turns",
      classname: "eval.turns.a",
      rule: "EVAL-001" as const,
      kind: "test" as const,
      scenario: "it-passes",
      title: "it passes",
      seconds: 1,
      result: { status: "passed" as const },
    }
    writeReceipts(out, 7, [])
    assert.deepEqual(JSON.parse(readFileSync(join(out, "results.json"), "utf8")), {
      seed: 7,
      cases: [],
    })
    writeReceipts(out, 7, [one])
    assert.equal(
      JSON.parse(readFileSync(join(out, "results.json"), "utf8")).cases.length,
      1,
    )
    assert.match(readFileSync(join(out, "junit.xml"), "utf8"), /EVAL-001/)
  })
})

describe("--only", () => {
  test("a filter that names no area, rule or check file is refused; an empty area is not", () => {
    assert.deepEqual(
      unmatchedOnly(entries, [
        "turns",
        "EVAL-001",
        "a.ts",
        "desktop",
        "EVAL-999",
        "typo",
      ]),
      ["EVAL-999", "typo"],
    )
  })

  test("pnpm eval exits non-zero when --only matches nothing", async () => {
    const code = await main(["--only", "no-such-check", "--out", join(root, "only")])
    assert.equal(code, 2)
  })
})
