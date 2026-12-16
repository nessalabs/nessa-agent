import assert from "node:assert/strict"
import {
  mkdtempSync,
  readdirSync,
  readFileSync,
  rmSync,
  writeFileSync,
  mkdirSync,
} from "node:fs"
import { tmpdir } from "node:os"
import { join, relative, sep } from "node:path"
import { after, describe, test } from "node:test"
import type {
  Capability,
  Invariant,
  InvariantVerdict,
  OracleControl,
  RecordSnapshot,
} from "./api.ts"
import { systemCapabilityEnv } from "./capabilities.ts"
import { isRetriedPass } from "./junit.ts"
import { modelRun } from "./model-run.ts"
import { systemProcesses } from "./process.ts"
import {
  discover,
  finalCases,
  floorCases,
  lateCases,
  replacementCases,
  tierFloors,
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
  SHRINK_MINUTES,
} from "./run.ts"
import { lateStops, runStory, story, type StartWorld } from "./story.ts"
import { waitFor } from "./wait.ts"
import { chaos } from "./chaos.ts"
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
  invariants: [
    {
      name: "nothing-planted",
      rule: "EVAL-003",
      records: [],
      faults: [],
      control: {
        name: "planted-row",
        plant: (snapshot) => ({
          ...snapshot,
          planted: [{ record: "planted", key: ["x"], value: 1 }],
        }),
      },
      check: (snapshot) =>
        Object.hasOwn(snapshot, "planted")
          ? { holds: false, why: "planted row" }
          : { holds: true },
    },
  ],
  envelope: { faults: [] },
  steps: 1,
})

const entries: readonly LoadedCheck[] = [
  { area: "turns", path: join(root, "turns/stories/a.ts"), check: passing },
  { area: "issues", path: join(root, "issues/stories/b.ts"), check: needsAgent },
  { area: "issues", path: join(root, "issues/stories/c.ts"), check: model },
]

const local = (path: string) => `/${relative(root, path).split(sep).join("/")}`

const planted = (name: string): OracleControl => ({
  name,
  plant: (snapshot) => ({ ...snapshot, planted: [] }),
})

const caught = (snapshot: RecordSnapshot): InvariantVerdict | undefined =>
  Object.hasOwn(snapshot, "planted") ? { holds: false, why: "planted" } : undefined

const absentFrom = (absent: readonly Capability[]) => (capability: Capability) =>
  absent.includes(capability) ? "absent in this test" : undefined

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
      late: lateStops(),
      absence: absentFrom([]),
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
      [
        { status: "notReached", missing: [], reason: "area not changed" },
        { status: "notReached", missing: [], reason: "area not changed" },
      ],
    )
  })

  test("a check whose world is declared wrong fails as a mistake, before any capability is asked and with no world started, and an unknown agent kind does not crash the run", async () => {
    const wrong = (scenario: string, world: object, needs: Capability[] = []) => ({
      area: "turns" as const,
      path: join(root, `turns/stories/${scenario}.ts`),
      check: story(
        { rule: "EVAL-002", scenario, needs, world: world as never },
        async () => {},
      ),
      profile: "quiet" as const,
    })
    let worlds = 0
    const cases = await runChecks(
      [
        wrong("no-gateway", { agents: { a: { kind: "codex", native: false } } }),
        wrong("two-codex", {
          gateway: {},
          agents: {
            a: { kind: "codex", native: false },
            b: { kind: "codex", native: false },
          },
        }),
        wrong("window-no-gateway", {}, ["world.window.chromium"]),
        wrong("unknown-kind", {
          gateway: {},
          agents: { a: { kind: "gemini", native: false } },
        }),
      ],
      parseRunArgs(["--seed", "1"]),
      {
        late: lateStops(),
        absence: absentFrom(["agent.mock", "world.local", "world.window.chromium"]),
        start: (options) => {
          worlds += 1
          return start(options)
        },
        seconds: () => 0,
        sleep,
      },
    )
    assert.equal(worlds, 0)
    assert.deepEqual(
      cases.map((entry) => [
        entry.result.status,
        entry.result.status === "failed" && entry.result.message,
      ]),
      [
        [
          "failed",
          "the check's world is declared wrong: agents run on a gateway, and the world starts none",
        ],
        [
          "failed",
          "the check's world is declared wrong: agents a and b are both codex: the gateway runs one runtime per agent kind",
        ],
        [
          "failed",
          "the check's world is declared wrong: a window opens on a gateway, and the world starts none",
        ],
        ["failed", 'the check\'s world is declared wrong: a has no agent kind "gemini"'],
      ],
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
      late: lateStops(),
      absence: absentFrom(["agent.modelClient"]),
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
        late: lateStops(),
        absence: absentFrom(["agent.modelClient"]),
        start: counting,
        seconds: () => 0,
        sleep,
      })
      assert.deepEqual(
        cases.map((entry) => [entry.rule, entry.kind, entry.result.status]),
        [
          ["EVAL-001", "test", "passed"],
          ["EVAL-002", "test", "notReached"],
          ["EVAL-003", "property", "passed"],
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
      const dependencies = {
        late: lateStops(),
        absence: absentFrom([]),
        start,
        seconds: () => 0,
        sleep,
      }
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
    "a model run that fails on every attempt is shrunk once, after the last, and its story is written under out/shrunk",
    { skip: worldless },
    async () => {
      let starts = 0
      const counting: StartWorld = (options) => {
        starts += 1
        return start(options)
      }
      let poked = false
      const run = modelRun({
        name: "always-broken",
        rules: ["EVAL-005", "EVAL-006"],
        needs: [],
        actions: [
          {
            name: "poke",
            run: async () => {
              poked = true
              return { reached: [{ rule: "EVAL-005", scenario: "poked" }] }
            },
          },
        ],
        invariants: [
          {
            name: "steady",
            rule: "EVAL-006",
            records: [],
            faults: [],
            control: planted("steady-control"),
            check: (snapshot) => caught(snapshot) ?? { holds: true },
          },
          {
            name: "loose",
            rule: "EVAL-006",
            records: [],
            faults: [],
            control: planted("loose-control"),
            check: () => ({ holds: true }),
          },
          {
            name: "never-poked",
            rule: "EVAL-005",
            records: [],
            faults: [],
            control: planted("never-poked-control"),
            check: (snapshot) => {
              const planting = caught(snapshot)
              if (planting) return planting
              const verdict = poked
                ? { holds: false as const, why: "poked" }
                : { holds: true as const }
              poked = false
              return verdict
            },
          },
        ],
        envelope: { faults: [] },
        steps: 1,
      })
      const out = mkdtempSync(join(root, "out-"))
      const args = parseRunArgs(["--seed", "1", "--retries", "2", "--out", out])
      const cases = await runChecks(
        [{ area: "turns", path: join(root, "m.ts"), check: run, profile: "quiet" }],
        args,
        {
          late: lateStops(),
          absence: absentFrom([]),
          start: counting,
          seconds: () => 0,
          sleep,
        },
      )
      const detail = (scenario: string) => {
        const result = cases.find((entry) => entry.scenario === scenario)?.result
        return result?.status === "failed" ? (result.detail ?? "") : ""
      }
      assert.equal(starts, 3 + 3)
      for (const scenario of ["never-poked", "poked"])
        assert.equal(
          detail(scenario).match(/shrunk to 1 of 1 steps \(no single step can go\)/g)
            ?.length,
          1,
        )
      assert.deepEqual(cases.find((entry) => entry.scenario === "steady")?.result, {
        status: "passed",
      })
      assert.match(detail("loose"), /^(?![\s\S]*shrunk)/)
      assert.equal(
        cases.find((entry) => entry.scenario === "loose")?.result.status,
        "failed",
      )
      assert.deepEqual(readdirSync(join(out, "shrunk")), [
        "always-broken-never-poked-1.ts",
      ])
      starts = 0
      const capped = mkdtempSync(join(root, "out-"))
      const again = await runChecks(
        [{ area: "turns", path: join(root, "m.ts"), check: run, profile: "quiet" }],
        parseRunArgs(["--seed", "1", "--out", capped]),
        {
          late: lateStops(),
          absence: absentFrom([]),
          start: counting,
          seconds: () => 0,
          sleep: (ms, signal) =>
            ms === SHRINK_MINUTES * 60 * 1000 ? Promise.resolve() : sleep(ms, signal),
        },
      )
      const stopped = again.find((entry) => entry.scenario === "never-poked")?.result
      assert.match(
        stopped?.status === "failed" ? (stopped.detail ?? "") : "",
        /not shrunk: stopped after [01] replays of the recorded trace, so no story was written/,
      )
      assert.ok(starts <= 2)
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
        control: planted(`${name}-control`),
        check: (snapshot) =>
          caught(snapshot) ??
          (check() ? { holds: true } : { holds: false, why: "first attempt" }),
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
        { late: lateStops(), absence: absentFrom([]), start, seconds: () => 0, sleep },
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
            control: planted("second-holds-control"),
            check: (snapshot) =>
              caught(snapshot) ??
              (attempts > 1 ? { holds: true } : { holds: false, why: "first attempt" }),
          },
        ],
        envelope: { faults: [] },
        steps: 1,
      })
      const cases = await runChecks(
        [{ area: "turns", path: join(root, "o.ts"), check: run, profile: "quiet" }],
        parseRunArgs(["--seed", "1", "--retries", "1"]),
        { late: lateStops(), absence: absentFrom([]), start, seconds: () => 0, sleep },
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
        late: lateStops(),
        absence: absentFrom([]),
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

  test("a check stopped at its budget keeps what its own wait said", async () => {
    let reach = () => {}
    const deadlineSleep = (_ms: number, abort?: AbortSignal) =>
      new Promise<void>((resolve) => {
        reach = resolve
        abort?.addEventListener("abort", () => resolve(), { once: true })
      })
    const waits = story(
      { rule: "EVAL-007", scenario: "waits", needs: [] },
      async ({ abort }) => {
        await waitFor(
          () => {
            reach()
            return "not yet"
          },
          () => false,
          abort,
          "the thing",
        )
      },
    )
    const clock = [0, 0, 3 * 60]
    const cases = await runChecks(
      [{ area: "issues", path: join(root, "w.ts"), check: waits, budgetMinutes: 8 }].map(
        (entry) => ({ ...entry, profile: "quiet" as const }),
      ),
      parseRunArgs(["--seed", "1"]),
      {
        late: lateStops(),
        absence: absentFrom([]),
        start: fakeStart,
        seconds: () => clock.shift() ?? 3 * 60,
        sleep: deadlineSleep,
        record: () => {},
      },
    )
    const result = cases[0].result
    assert.equal(result.status, "failed")
    assert.match(
      result.status === "failed" ? (result.detail ?? "") : "",
      /^Error: stopped waiting for the thing; last read nothing$/,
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

describe("what a tier requires, what an area replaced, and worlds that started late", () => {
  const floorRoot = join(root, "floors")
  const writeArea = (area: string, files: Record<string, unknown>) => {
    mkdirSync(join(floorRoot, area), { recursive: true })
    for (const [name, value] of Object.entries(files))
      writeFileSync(join(floorRoot, area, name), JSON.stringify(value))
  }
  writeArea("turns", {
    "ci.json": {
      area: "turns",
      budgetMinutes: { pr: 8 },
      tiers: { pr: { profile: "quiet", requires: ["world.local", "records.read"] } },
    },
  })
  writeArea("issues", {
    "ci.json": {
      area: "issues",
      budgetMinutes: { pr: 8, full: 8 },
      tiers: { pr: { profile: "quiet" }, full: { profile: "default" } },
    },
  })
  const noGateway = (capability: Capability) =>
    capability === "world.local" || capability === "records.read"
      ? "no gateway binary at /nonexistent"
      : undefined

  test("a required capability that is absent fails the tier by name and why", () => {
    const options = { ...parseRunArgs(["--seed", "1"]), tier: "pr" as const }
    const floors = tierFloors([], options, floorRoot)
    assert.deepEqual(
      floors.map((floor) => [floor.area, floor.requires]),
      [
        ["turns", ["world.local", "records.read"]],
        ["issues", []],
      ],
    )
    assert.deepEqual(
      floorCases(floors, noGateway).map((entry) => [entry.suite, entry.result]),
      [
        [
          "eval.turns",
          {
            status: "failed",
            message:
              "turns tier pr requires world.local, which is absent: no gateway binary at /nonexistent",
          },
        ],
        [
          "eval.turns",
          {
            status: "failed",
            message:
              "turns tier pr requires records.read, which is absent: no gateway binary at /nonexistent",
          },
        ],
      ],
    )
  })

  test("negative control: present requirements, a run without a tier, and areas the run did not select add nothing", () => {
    const options = { ...parseRunArgs(["--seed", "1"]), tier: "pr" as const }
    assert.deepEqual(
      floorCases(tierFloors([], options, floorRoot), () => undefined),
      [],
    )
    assert.deepEqual(tierFloors([], parseRunArgs(["--seed", "1"]), floorRoot), [])
    assert.deepEqual(
      tierFloors([], options, floorRoot, new Map([["issues", "changed"]])).map(
        (floor) => floor.area,
      ),
      ["issues"],
    )
    assert.deepEqual(
      tierFloors([], { ...options, only: ["EVAL-002"] }, floorRoot).map(
        (floor) => floor.area,
      ),
      [],
    )
  })

  test("pnpm eval --tier pr fails by name when the gateway is missing", async () => {
    const before = process.env.MCP_LIVE_NESSA
    process.env.MCP_LIVE_NESSA = "/nonexistent/nessa"
    try {
      const out = join(root, "floor-main")
      const code = await main([
        "--tier",
        "pr",
        "--only",
        "turns",
        "--seed",
        "1",
        "--out",
        out,
      ])
      assert.equal(code, 1)
      const junitText = readFileSync(join(out, "junit.xml"), "utf8")
      assert.match(
        junitText,
        /turns tier pr requires world\.local, which is absent: no gateway binary at \/nonexistent\/nessa/,
      )
    } finally {
      if (before === undefined) delete process.env.MCP_LIVE_NESSA
      else process.env.MCP_LIVE_NESSA = before
    }
  })

  test("a case that replaced an old place fails on its tier when it was not reached or never ran", () => {
    writeArea("issues", {
      "replaced.json": {
        area: "issues",
        replaced: [
          {
            path: "verification/desktop/scripts/old-check.mjs",
            cases: [
              { rule: "EVAL-002", scenario: "needs-an-agent", tier: "pr" },
              { rule: "EVAL-002", scenario: "needs-an-agent", tier: "full" },
              { rule: "EVAL-009", scenario: "never-written", tier: "pr" },
            ],
          },
        ],
      },
    })
    const options = {
      ...parseRunArgs(["--seed", "1"]),
      tier: "pr" as const,
      only: ["issues"],
    }
    const issues = entries.filter((entry) => entry.area === "issues")
    const planned = plan(issues, options, floorRoot)
    const notReached = {
      suite: "eval.issues",
      classname: "eval.issues.b",
      rule: "EVAL-002" as const,
      kind: "test" as const,
      scenario: "needs-an-agent",
      title: "needs an agent",
      seconds: 0,
      result: { status: "notReached" as const, missing: ["agent.modelClient" as const] },
    }
    assert.deepEqual(
      replacementCases(issues, planned, [notReached], options, floorRoot).map(
        (entry) => entry.result.status === "failed" && entry.result.message,
      ),
      [
        "replaces verification/desktop/scripts/old-check.mjs: EVAL-002|needs-an-agent was not reached (not reached: agent.modelClient)",
        "replaces verification/desktop/scripts/old-check.mjs: EVAL-009|never-written was not reached (no check produced it)",
      ],
    )
    const passed = { ...notReached, result: { status: "passed" as const } }
    assert.deepEqual(
      replacementCases(issues, planned, [passed], options, floorRoot).map(
        (entry) => entry.result.status === "failed" && entry.result.message,
      ),
      [
        "replaces verification/desktop/scripts/old-check.mjs: EVAL-009|never-written was not reached (no check produced it)",
      ],
    )
    const secondShard = { ...options, shard: { index: 2, count: 2 } }
    assert.deepEqual(
      replacementCases(
        issues,
        plan(issues, secondShard, floorRoot),
        [],
        secondShard,
        floorRoot,
      ),
      [],
    )
    assert.deepEqual(
      replacementCases(
        issues,
        planned,
        [],
        { ...options, only: ["EVAL-002"] },
        floorRoot,
      ),
      [],
    )
  })

  test("a story's context.agents is the world's handle for each agent the story declared", async () => {
    const handle = { name: "codex", kind: "codex" }
    let seen: unknown
    const result = await runStory(
      story(
        {
          rule: "EVAL-010",
          scenario: "agents-in-context",
          needs: [],
          world: { agents: { codex: { kind: "codex", native: false } } },
        },
        async (context) => {
          seen = context.agents
        },
      ),
      {
        chaos: chaos.quiet(),
        seed: 1,
        start: async () =>
          ({
            gateway: undefined,
            agent: (name: string) => {
              assert.equal(name, "codex")
              return handle
            },
            stop: async () => ({ verdict: "pass", problems: [] }),
          }) as unknown as OwnedWorld,
        late: lateStops(),
      },
    )
    assert.equal(result.status, "passed")
    assert.deepEqual(seen, { codex: handle })
  })

  test("a world that starts after its check's deadline is stopped, awaited, and its leak fails the run", async () => {
    const late = lateStops()
    let release: (world: OwnedWorld) => void = () => {}
    const starting = new Promise<OwnedWorld>((resolve) => {
      release = resolve
    })
    const deadline = new AbortController()
    deadline.abort("over budget")
    const result = await runStory(
      story({ rule: "EVAL-010", scenario: "starts-late", needs: [] }, async () => {}),
      {
        chaos: chaos.quiet(),
        seed: 1,
        start: () => starting,
        late,
        abort: deadline.signal,
      },
    )
    assert.deepEqual(result, { status: "failed", message: "over budget" })
    const leak = "process left running after the world stopped: pid 4242 nessa server"
    release({
      stop: async () => ({ verdict: "fail", problems: [leak] }),
    } as unknown as OwnedWorld)
    const reports = await late.settle()
    assert.deepEqual(reports, [{ verdict: "fail", problems: [leak] }])
    assert.deepEqual(
      lateCases(reports).map((entry) => entry.result),
      [
        {
          status: "failed",
          message: "a world that started after its check's deadline did not stop clean",
          detail: leak,
        },
      ],
    )
    assert.deepEqual(lateCases([{ verdict: "pass", problems: [] }]), [])
  })
})

describe("parallel runner (--concurrency)", () => {
  const makeWorld =
    (onStop: () => void): StartWorld =>
    async () =>
      ({
        stop: async () => {
          onStop()
          return { verdict: "pass", problems: [] }
        },
        person: () => {
          throw new Error("no people")
        },
      }) as unknown as OwnedWorld

  const plannedStory = (scenario: string, body: () => Promise<void>): Planned => ({
    area: "turns",
    path: join(root, `turns/stories/${scenario}.ts`),
    check: story({ rule: "EVAL-011", scenario, needs: [] }, body),
    profile: "quiet",
  })

  test("--concurrency defaults to 1, accepts positive integers, and rejects invalid values", () => {
    assert.equal(parseRunArgs(["--seed", "1"]).concurrency, 1)
    assert.equal(parseRunArgs(["--seed", "1", "--concurrency", "2"]).concurrency, 2)
    assert.throws(() => parseRunArgs(["--concurrency", "0"]), /--concurrency/)
    assert.throws(() => parseRunArgs(["--concurrency", "-1"]), /--concurrency/)
    assert.throws(() => parseRunArgs(["--concurrency", "1.5"]), /--concurrency/)
  })

  test("--concurrency 2 runs checks concurrently and returns cases in planned order", async () => {
    let markSecondStarted = () => {}
    const secondStarted = new Promise<void>((resolve) => {
      markSecondStarted = resolve
    })
    const completed: string[] = []
    const planned: Planned[] = [
      plannedStory("first", async () => {
        await secondStarted
        completed.push("first")
      }),
      plannedStory("second", async () => {
        markSecondStarted()
        completed.push("second")
      }),
      plannedStory("third", async () => {
        completed.push("third")
      }),
    ]
    const cases = await runChecks(
      planned,
      parseRunArgs(["--seed", "1", "--concurrency", "2"]),
      {
        late: lateStops(),
        absence: absentFrom([]),
        start: makeWorld(() => {}),
        seconds: () => 0,
        sleep,
      },
    )
    assert.equal(completed[0], "second")
    assert.deepEqual(
      cases.map((entry) => [entry.scenario, entry.result.status]),
      [
        ["first", "passed"],
        ["second", "passed"],
        ["third", "passed"],
      ],
    )
  })

  test("when a parallel worker rejects, queued checks do not start, in-flight cleanup is awaited, completed receipts are retained, and the original error is propagated", async () => {
    let markSecondStarted = () => {}
    const secondStarted = new Promise<void>((resolve) => {
      markSecondStarted = resolve
    })
    let releaseSecond = () => {}
    const secondCanFinish = new Promise<void>((resolve) => {
      releaseSecond = resolve
    })
    let markFirstRejected = () => {}
    const firstRejected = new Promise<void>((resolve) => {
      markFirstRejected = resolve
    })

    const started: string[] = []
    let stoppedCount = 0
    const recorded: (readonly string[])[] = []
    const boom = new Error("receipt write failed")
    let recordCalls = 0

    const planned: Planned[] = [
      plannedStory("first", async () => {
        started.push("first")
        await secondStarted
      }),
      plannedStory("second", async () => {
        started.push("second")
        markSecondStarted()
        await secondCanFinish
      }),
      plannedStory("third", async () => {
        started.push("third")
      }),
    ]

    let settled = false
    let caughtError: unknown
    const done = runChecks(planned, parseRunArgs(["--seed", "1", "--concurrency", "2"]), {
      late: lateStops(),
      absence: absentFrom([]),
      start: makeWorld(() => {
        stoppedCount += 1
      }),
      seconds: () => 0,
      sleep,
      record: (sofar) => {
        recordCalls += 1
        if (recordCalls === 1) {
          markFirstRejected()
          throw boom
        }
        recorded.push(sofar.map((entry) => entry.scenario))
      },
    }).then(
      () => {
        settled = true
      },
      (error: unknown) => {
        settled = true
        caughtError = error
      },
    )

    await firstRejected
    for (let turn = 0; turn < 5; turn += 1) await Promise.resolve()

    assert.equal(settled, false)
    assert.deepEqual(started, ["first", "second"])
    assert.equal(stoppedCount, 1)

    releaseSecond()
    await done

    assert.equal(settled, true)
    assert.equal(caughtError, boom)
    assert.deepEqual(started, ["first", "second"])
    assert.equal(stoppedCount, 2)
    assert.deepEqual(recorded, [["first", "second"]])
  })

  test("when a second parallel worker also rejects while draining, the first error is preserved", async () => {
    let markSecondStarted = () => {}
    const secondStarted = new Promise<void>((resolve) => {
      markSecondStarted = resolve
    })
    let releaseSecond = () => {}
    const secondCanFinish = new Promise<void>((resolve) => {
      releaseSecond = resolve
    })
    let markFirstRejected = () => {}
    const firstRejected = new Promise<void>((resolve) => {
      markFirstRejected = resolve
    })

    const started: string[] = []
    const firstBoom = new Error("first worker error")
    const secondBoom = new Error("second worker error")
    let recordCalls = 0

    const planned: Planned[] = [
      plannedStory("first", async () => {
        started.push("first")
        await secondStarted
      }),
      plannedStory("second", async () => {
        started.push("second")
        markSecondStarted()
        await secondCanFinish
      }),
      plannedStory("third", async () => {
        started.push("third")
      }),
    ]

    const run = runChecks(planned, parseRunArgs(["--seed", "1", "--concurrency", "2"]), {
      late: lateStops(),
      absence: absentFrom([]),
      start: makeWorld(() => {}),
      seconds: () => 0,
      sleep,
      record: () => {
        recordCalls += 1
        if (recordCalls === 1) {
          markFirstRejected()
          throw firstBoom
        }
        throw secondBoom
      },
    })

    await firstRejected
    releaseSecond()

    await assert.rejects(run, (error: unknown) => error === firstBoom)
    assert.deepEqual(started, ["first", "second"])
  })
})
