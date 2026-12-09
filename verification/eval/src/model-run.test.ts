import assert from "node:assert/strict"
import { mkdtempSync, rmSync, writeFileSync } from "node:fs"
import { dirname, join } from "node:path"
import { describe, test } from "node:test"
import { fileURLToPath } from "node:url"
import type {
  Action,
  FaultKind,
  HarnessVariant,
  Invariant,
  RecordRow,
  RecordSnapshot,
  Story,
} from "./api.ts"
import { chaos, seededRandom } from "./chaos.ts"
import { absences, systemCapabilityEnv } from "./capabilities.ts"
import {
  applyFault,
  controlCaught,
  modelRun,
  exploreModel,
  replay,
  runModel,
  shrinkFailure,
  storyFile,
} from "./model-run.ts"
import { load } from "./run.ts"
import { NotReachedError } from "./api.ts"
import { systemProcesses } from "./process.ts"
import { lateStops, runStory, type StartWorld } from "./story.ts"
import { realTimer } from "./time.ts"
import { startWorld } from "./world.ts"

const worldless = process.platform === "win32" && "the world runs on Linux and macOS"

type Store = { sent: number[]; delivered: number[] }

function harness(store: Store): HarnessVariant {
  return {
    name: "local",
    provides: [],
    capabilities: {
      hasPage: false,
      hasSimClock: false,
      needsRoot: false,
      hasPostgres: false,
    },
    prepare: async () => ({
      gateway: {
        url: "http://127.0.0.1:1",
        ownerTokenFile: "/dev/null",
        directory: "/tmp",
        namespace: "/tmp",
        appTokenFile: "/dev/null",
      },
      dispose: async () => {},
      processes: [],
      records: {
        records: ["messages"],
        rows: async (): Promise<readonly RecordRow[]> => [
          ...store.delivered
            .map((id, at) => ({
              record: "messages",
              key: [id, at],
              value: { id, state: "delivered" },
            }))
            .reverse(),
          ...store.sent.map((id) => ({
            record: "messages",
            key: [id],
            value: { id, state: "sent" },
          })),
        ],
      },
    }),
  }
}

const deliveredOnce: Invariant = {
  name: "delivered-at-most-once",
  rule: "SWARM-004",
  records: ["messages"],
  faults: [],
  control: {
    name: "duplicate-delivery",
    plant: (snapshot) => ({
      ...snapshot,
      messages: [
        ...snapshot.messages,
        ...snapshot.messages
          .filter((row) => (row.value as { state: string }).state === "delivered")
          .slice(0, 1),
      ],
    }),
  },
  check: (snapshot: RecordSnapshot) => {
    const seen = new Set<unknown>()
    for (const row of snapshot.messages) {
      const value = row.value as { id: number; state: string }
      if (value.state !== "delivered") continue
      if (seen.has(value.id))
        return { holds: false, why: `message ${value.id} delivered twice` }
      seen.add(value.id)
    }
    return { holds: true }
  },
}

const PLANTED = { record: "messages", key: [-1], value: { id: -1, state: "planted" } }

function tidy(name: string): Invariant {
  return {
    name,
    rule: "SWARM-004",
    records: ["messages"],
    faults: [],
    control: {
      name: `${name}-control`,
      plant: (snapshot) => ({ ...snapshot, messages: [...snapshot.messages, PLANTED] }),
    },
    check: (snapshot) =>
      snapshot.messages.some((row) => row.value === PLANTED.value)
        ? { holds: false, why: "a planted row" }
        : { holds: true },
  }
}

function actions(store: Store, options: { duplicateAt?: number } = {}): Action[] {
  let count = 0
  return [
    {
      name: "send",
      run: async () => {
        count += 1
        store.sent.push(count)
        return { reached: [{ rule: "SWARM-001", scenario: "send-accepted" }] }
      },
    },
    {
      name: "deliver",
      enabled: () => store.sent.length > store.delivered.length,
      run: async () => {
        const next = store.sent.find((id) => !store.delivered.includes(id))
        if (next !== undefined) store.delivered.push(next)
        if (
          options.duplicateAt !== undefined &&
          store.delivered.length === options.duplicateAt
        )
          store.delivered.push(store.delivered[0])
        return { reached: [{ rule: "SWARM-004", scenario: "delivered-once" }] }
      },
    },
  ]
}

const late = lateStops()

const start: StartWorld = (options) =>
  startWorld(options, {
    processes: systemProcesses(),
    timer: realTimer(),
    capabilities: systemCapabilityEnv(),
  })

function run(store: Store, duplicateAt?: number, steps = 20) {
  return modelRun({
    name: "delivery",
    rules: ["SWARM-001", "SWARM-004"],
    needs: [],
    world: { gateway: harness(store) },
    actions: actions(store, { duplicateAt }),
    invariants: [deliveredOnce],
    envelope: { faults: [] },
    steps,
  })
}

describe("model runs", () => {
  test("at most six action kinds", () => {
    const many = Array.from({ length: 7 }, (_, index) => ({
      name: `a${index}`,
      run: async () => {},
    }))
    assert.throws(
      () =>
        modelRun({
          name: "too-many",
          rules: ["SWARM-001"],
          needs: [],
          actions: many,
          invariants: [],
          envelope: { faults: [] },
        }),
      /7 action kinds, at most 6/,
    )
  })

  test("agent faults in the envelope need fault.agent, which is not shipped, never agent.mock", () => {
    const crashing = modelRun({
      name: "agent-faults",
      rules: ["SWARM-004"],
      needs: [],
      actions: [{ name: "noop", run: async () => {} }],
      invariants: [deliveredOnce],
      envelope: { faults: ["agentCrash", "agentHang"] },
    })
    assert.deepEqual(crashing.needs, ["fault.agent"])
    assert.equal(absences(systemCapabilityEnv())("fault.agent"), "not shipped yet")
  })

  test("an invariant names a rule of the run and holds only under faults of the envelope", () => {
    assert.throws(
      () =>
        modelRun({
          name: "x",
          rules: ["SWARM-001"],
          needs: [],
          actions: actions({ sent: [], delivered: [] }),
          invariants: [deliveredOnce],
          envelope: { faults: [] },
        }),
      /serves SWARM-004, not one of the run's rules/,
    )
    assert.throws(
      () =>
        modelRun({
          name: "x",
          rules: ["SWARM-004"],
          needs: [],
          actions: actions({ sent: [], delivered: [] }),
          invariants: [{ ...deliveredOnce, faults: ["restart"] }],
          envelope: { faults: [] },
        }),
      /outside the envelope/,
    )
  })

  test("a run with no invariant is refused", () => {
    assert.throws(
      () =>
        modelRun({
          name: "x",
          rules: ["SWARM-004"],
          needs: [],
          actions: actions({ sent: [], delivered: [] }),
          invariants: [],
          atEnd: [],
          envelope: { faults: [] },
        }),
      /at least one invariant/,
    )
  })

  test("a process fault on a world that owns no process fails instead of passing as applied", async () => {
    const killed: string[] = []
    const world = (names: readonly string[]) =>
      ({
        world: {
          faults: {
            processes: () => names,
            kill: async (name: string) => {
              killed.push(name)
            },
            restart: async () => {},
          },
        },
      }) as unknown as Parameters<typeof applyFault>[1]
    for (const fault of ["kill", "restart"] as const)
      await assert.rejects(
        applyFault(fault, world([]), (items) => items[0]),
        /owns no process/,
      )
    assert.equal(
      await applyFault("kill", world(["gateway"]), (items) => items[0]),
      "kill gateway",
    )
    assert.deepEqual(killed, ["gateway"])
    const killedLinks: string[] = []
    const restarted: string[] = []
    const linked = {
      world: {
        faults: {
          processes: () => ["replica-a", "link-a", "link-b"],
          kill: async (name: string) => {
            killedLinks.push(name)
          },
          restart: async (name: string) => {
            restarted.push(name)
          },
        },
      },
    } as unknown as Parameters<typeof applyFault>[1]
    assert.equal(
      await applyFault("partition", linked, (items) => items[0]),
      "partition link-a",
    )
    const led = {
      world: {
        faults: linked.world.faults,
        records: {
          read: async () => [{ value: { slot: "b", role: "leader" } }],
        },
      },
    } as unknown as Parameters<typeof applyFault>[1]
    assert.equal(
      await applyFault("partition", led, (items) => items[0]),
      "partition link-b",
    )
    assert.deepEqual(killedLinks, ["link-a", "link-b"])
    assert.deepEqual(restarted, [])
    await assert.rejects(
      applyFault("partition", world(["gateway"]), (items) => items[0]),
      /no store link/,
    )
  })

  test("proxy, store, jitter and clock faults go to the world's own handles, so a drawn fault is never a green skip", async () => {
    const calls: string[] = []
    const record =
      (name: string) =>
      async (...args: unknown[]) => {
        calls.push([name, ...args.map((arg) => JSON.stringify(arg))].join(" "))
      }
    const context = {
      world: {
        faults: {
          proxy: {
            delay: record("delay"),
            stall: record("stall"),
            drop: record("drop"),
            heal: record("heal"),
          },
          slowStore: { set: record("slowStore"), clear: record("clear") },
          jitter: { set: record("jitter"), clear: record("clear") },
        },
        clock: { warps: ["monotonic"], warp: record("warp") },
      },
    } as unknown as Parameters<typeof applyFault>[1]
    const first = <T>(items: readonly T[]) => items[0]
    for (const fault of [
      "proxyDelay",
      "proxyStall",
      "proxyDrop",
      "slowStore",
      "jitter",
      "clockWarp",
    ] as const)
      await applyFault(fault, context, first)
    assert.deepEqual(calls, [
      "delay 20",
      "stall",
      "heal",
      "drop",
      "heal",
      'slowStore {"seed":1,"maxMs":5}',
      'jitter {"seed":1,"maxMs":5}',
      'warp "monotonic" 1000',
    ])
  })

  test("envelope faults add the capabilities that drive them", () => {
    const check = modelRun({
      name: "x",
      rules: ["SWARM-004"],
      needs: [],
      actions: actions({ sent: [], delivered: [] }),
      invariants: [{ ...deliveredOnce, faults: ["proxyDelay", "restart"] }],
      envelope: { faults: ["proxyDelay", "restart"] },
    })
    assert.deepEqual(check.needs, ["fault.proxy", "fault.kill"])
  })

  test(
    "one case per reached (rule, scenario) and one per invariant, all passing on a clean run",
    { skip: worldless },
    async () => {
      const store: Store = { sent: [], delivered: [] }
      const cases = await runModel(run(store), {
        chaos: chaos.quiet(),
        seed: 7,
        start,
        late,
      })
      assert.deepEqual(
        cases.map((entry) => [entry.rule, entry.scenario, entry.result.status]),
        [
          ["SWARM-001", "send-accepted", "passed"],
          ["SWARM-004", "delivered-once", "passed"],
          ["SWARM-004", "delivered-at-most-once", "passed"],
        ],
      )
    },
  )

  test(
    "a scenario the trace never reached is not written",
    { skip: worldless },
    async () => {
      const store: Store = { sent: [], delivered: [] }
      const cases = await runModel(run(store, undefined, 1), {
        chaos: chaos.quiet(),
        seed: 7,
        start,
        late,
      })
      assert.ok(!cases.some((entry) => entry.scenario === "delivered-once"))
    },
  )

  test(
    "the invariant is checked after every action, and a break fails with its step and trace",
    { skip: worldless },
    async () => {
      const store: Store = { sent: [], delivered: [] }
      const cases = await runModel(run(store, 2), {
        chaos: chaos.quiet(),
        seed: 7,
        start,
        late,
      })
      const broken = cases.find((entry) => entry.scenario === "delivered-at-most-once")
      assert.equal(broken?.result.status, "failed")
      assert.match(
        broken?.result.status === "failed" ? broken.result.message : "",
        /delivered-at-most-once broke at step \d+: message 1 delivered twice/,
      )
      assert.equal(
        cases.find((entry) => entry.scenario === "send-accepted")?.result.status,
        "passed",
      )
      assert.equal(store.delivered.length, 3)
    },
  )

  test(
    "invariants the run never evaluated fail as never checked; negative control: on a clean run they pass",
    { skip: worldless },
    async () => {
      const holds = (name: string): Invariant => tidy(name)
      const breaks: Invariant = {
        ...holds("breaks-at-once"),
        check: () => ({ holds: false, why: "planted" }),
      }
      const shaped = (store: Store, first: Invariant) =>
        modelRun({
          name: "delivery",
          rules: ["SWARM-001", "SWARM-004"],
          needs: [],
          world: { gateway: harness(store) },
          actions: actions(store),
          invariants: [first, holds("after-the-break")],
          atEnd: [holds("at-the-end")],
          envelope: { faults: [] },
          steps: 20,
        })
      const statuses = (cases: Awaited<ReturnType<typeof runModel>>) =>
        Object.fromEntries(
          cases
            .filter((entry) => entry.scenario !== "send-accepted")
            .filter((entry) => entry.scenario !== "delivered-once")
            .map((entry) => [
              entry.scenario,
              entry.result.status === "failed" &&
              entry.result.message.startsWith("never checked")
                ? entry.result.message
                : entry.result.status,
            ]),
        )
      const broken = await runModel(shaped({ sent: [], delivered: [] }, breaks), {
        chaos: chaos.quiet(),
        seed: 7,
        start,
        late,
      })
      const stoppedAt = broken.find((entry) => entry.scenario === "breaks-at-once")
      const step =
        stoppedAt?.result.status === "failed"
          ? /broke at step (\d+)/.exec(stoppedAt.result.message)?.[1]
          : undefined
      assert.ok(step)
      assert.equal(step, "0")
      assert.deepEqual(statuses(broken), {
        "breaks-at-once": "failed",
        "after-the-break": `never checked: the run stopped at step ${step}`,
        "at-the-end": `never checked: the run stopped at step ${step}`,
      })
      const clean = await runModel(shaped({ sent: [], delivered: [] }, deliveredOnce), {
        chaos: chaos.quiet(),
        seed: 7,
        start,
        late,
      })
      assert.deepEqual(statuses(clean), {
        "delivered-at-most-once": "passed",
        "after-the-break": "passed",
        "at-the-end": "passed",
      })
    },
  )

  test(
    "a run stopped at its deadline takes no further step; negative control: unstopped it runs every step",
    { skip: worldless },
    async () => {
      const counted = (stopAfter?: AbortController) => {
        let taken = 0
        const step: Action = {
          name: "step",
          run: async () => {
            taken += 1
            if (taken === 3) stopAfter?.abort("over budget")
          },
        }
        const check = modelRun({
          name: "counted",
          rules: ["SWARM-001", "SWARM-004"],
          needs: [],
          world: { gateway: harness({ sent: [], delivered: [] }) },
          actions: [step],
          invariants: [deliveredOnce],
          envelope: { faults: [] },
          steps: 10,
        })
        return { check, taken: () => taken }
      }
      const deadline = new AbortController()
      const stopped = counted(deadline)
      const cases = await runModel(stopped.check, {
        chaos: chaos.quiet(),
        seed: 7,
        start,
        late,
        abort: deadline.signal,
      })
      await new Promise((resolve) => setTimeout(resolve, 50))
      assert.equal(stopped.taken(), 3)
      assert.ok(cases.every((entry) => entry.result.status === "failed"))
      const free = counted()
      await runModel(free.check, { chaos: chaos.quiet(), seed: 7, start, late })
      assert.equal(free.taken(), 10)
    },
  )

  test("the same seed draws the same actions", { skip: worldless }, async () => {
    const first: Store = { sent: [], delivered: [] }
    const second: Store = { sent: [], delivered: [] }
    await runModel(run(first), { chaos: chaos.quiet(), seed: 11, start, late })
    await runModel(run(second), { chaos: chaos.quiet(), seed: 11, start, late })
    assert.deepEqual(first, second)
  })

  test("an oracle control is caught by its invariant; a control that plants nothing is not", () => {
    const snapshot: RecordSnapshot = {
      messages: [
        { record: "messages", key: [1, 0], value: { id: 1, state: "delivered" } },
      ],
    }
    assert.equal(controlCaught(deliveredOnce, snapshot, []), true)
    assert.equal(
      controlCaught(
        { ...deliveredOnce, control: { name: "nothing", plant: (same) => same } },
        snapshot,
        [],
      ),
      false,
    )
  })

  const statusOf = (cases: Awaited<ReturnType<typeof runModel>>, scenario: string) => {
    const result = cases.find((entry) => entry.scenario === scenario)?.result
    return result?.status === "failed" ? result.message : result?.status
  }

  const single = (
    invariant: Invariant,
    extra: Partial<Parameters<typeof modelRun>[0]> = {},
  ) =>
    modelRun({
      name: "single",
      rules: ["SWARM-004"],
      needs: [],
      world: { gateway: harness({ sent: [], delivered: [] }) },
      actions: [{ name: "idle", run: async () => {} }],
      invariants: [invariant],
      envelope: { faults: [] },
      steps: 3,
      ...extra,
    })

  test(
    "a control that is not caught after the last snapshot fails its invariant; negative control: a caught one passes",
    { skip: worldless },
    async () => {
      const options = { chaos: chaos.quiet(), seed: 7, start, late }
      const nothingPlanted: Invariant = {
        ...tidy("plants-nothing"),
        control: { name: "nothing", plant: (snapshot) => snapshot },
      }
      const alwaysTrue: Invariant = {
        ...tidy("always-true"),
        check: () => ({ holds: true }),
      }
      assert.equal(
        statusOf(await runModel(single(nothingPlanted), options), "plants-nothing"),
        "control not caught: nothing planted into the last snapshot still holds",
      )
      assert.equal(
        statusOf(await runModel(single(alwaysTrue), options), "always-true"),
        "control not caught: always-true-control planted into the last snapshot still holds",
      )
      assert.equal(
        statusOf(await runModel(single(tidy("caught")), options), "caught"),
        "passed",
      )
    },
  )

  test(
    "a reached run whose actions are all disabled fails every invariant as never checked",
    { skip: worldless },
    async () => {
      const cases = await runModel(
        single(tidy("idle-invariant"), {
          actions: [{ name: "never", enabled: () => false, run: async () => {} }],
        }),
        { chaos: chaos.quiet(), seed: 7, start, late },
      )
      assert.match(
        statusOf(cases, "idle-invariant") ?? "",
        /^never checked: the run stopped at step 0/,
      )
    },
  )

  test("an invariant that reads effects needs effects.canary, and is not reached without it", async () => {
    const reader: Invariant = { ...tidy("reads-effects"), reads: ["effects"] }
    const check = single(reader)
    assert.deepEqual(check.needs, ["effects.canary"])
    assert.deepEqual(single(tidy("no-effects")).needs, [])
    const cases = await runModel(check, {
      chaos: chaos.quiet(),
      seed: 7,
      start: async (options) => {
        assert.ok(options.needs.includes("effects.canary"))
        throw new NotReachedError(["effects.canary"])
      },
      late,
    })
    assert.deepEqual(
      cases.map((entry) => entry.result),
      [{ status: "notReached", missing: ["effects.canary"] }],
    )
  })

  test(
    "an invariant that reads effects without declaring them fails rather than passing on none",
    { skip: worldless },
    async () => {
      const sneaky: Invariant = {
        ...tidy("sneaky"),
        check: (_snapshot, effects) =>
          effects.length === 0 ? { holds: true } : { holds: false, why: "an effect" },
      }
      const cases = await runModel(single(sneaky), {
        chaos: chaos.quiet(),
        seed: 7,
        start,
        late,
      })
      assert.match(
        statusOf(cases, "sneaky") ?? "",
        /sneaky reads effects without declaring reads: \["effects"\]/,
      )
    },
  )

  test("chaos profiles: quiet never draws a fault, brutal draws from the envelope only", () => {
    const allowed: readonly FaultKind[] = ["kill", "restart"]
    const quiet = chaos.quiet().schedule(3)
    const brutal = chaos.brutal().schedule(3)
    const quietDraws = Array.from({ length: 200 }, (_, step) => quiet.draw(step, allowed))
    const brutalDraws = Array.from({ length: 200 }, (_, step) =>
      brutal.draw(step, allowed),
    )
    assert.ok(quietDraws.every((fault) => fault === undefined))
    assert.ok(brutalDraws.some((fault) => fault !== undefined))
    assert.ok(
      brutalDraws.every((fault) => fault === undefined || allowed.includes(fault)),
    )
    assert.deepEqual(
      brutalDraws,
      Array.from({ length: 200 }, (_, step) =>
        chaos.brutal().schedule(3).draw(step, allowed),
      ),
    )
  })

  test(
    "settle runs after the last action and before atEnd invariants are checked; negative control: without settle atEnd sees unsettled state",
    { skip: worldless },
    async () => {
      const allDelivered: Invariant = {
        name: "all-delivered-at-end",
        rule: "SWARM-004",
        records: ["messages"],
        faults: [],
        control: {
          name: "undelivered-message",
          plant: (snapshot) => ({
            ...snapshot,
            messages: [
              ...snapshot.messages,
              { record: "messages", key: [999], value: { id: 999, state: "sent" } },
            ],
          }),
        },
        check: (snapshot) => {
          const delivered = new Set(
            snapshot.messages
              .filter((row) => (row.value as { state: string }).state === "delivered")
              .map((row) => (row.value as { id: number }).id),
          )
          const pending = snapshot.messages.filter(
            (row) =>
              (row.value as { state: string }).state === "sent" &&
              !delivered.has((row.value as { id: number }).id),
          )
          return pending.length === 0
            ? { holds: true }
            : { holds: false, why: `${pending.length} message(s) still undelivered` }
        },
      }
      const make = (store: Store, withSettle: boolean) => {
        let settled = 0
        const spec = modelRun({
          name: "settle-check",
          rules: ["SWARM-001", "SWARM-004"],
          needs: [],
          world: { gateway: harness(store) },
          actions: [
            {
              name: "send-only",
              run: async () => {
                store.sent.push(store.sent.length + 1)
              },
            },
          ],
          invariants: [deliveredOnce],
          atEnd: [allDelivered],
          settle: withSettle
            ? async () => {
                settled += 1
                for (const id of store.sent) {
                  if (!store.delivered.includes(id)) store.delivered.push(id)
                }
              }
            : undefined,
          envelope: { faults: [] },
          steps: 3,
        })
        return { spec, settled: () => settled }
      }

      const settledStore: Store = { sent: [], delivered: [] }
      const withSettle = make(settledStore, true)
      const passed = await runModel(withSettle.spec, {
        chaos: chaos.quiet(),
        seed: 7,
        start,
        late,
      })
      assert.equal(withSettle.settled(), 1)
      assert.equal(statusOf(passed, "all-delivered-at-end"), "passed")

      const unsettledStore: Store = { sent: [], delivered: [] }
      const withoutSettle = make(unsettledStore, false)
      const failed = await runModel(withoutSettle.spec, {
        chaos: chaos.quiet(),
        seed: 7,
        start,
        late,
      })
      assert.match(
        statusOf(failed, "all-delivered-at-end") ?? "",
        /3 message\(s\) still undelivered/,
      )
    },
  )
})

function freshHarness(store: Store, reset: () => void): HarnessVariant {
  const base = harness(store)
  return {
    ...base,
    prepare: async (context) => {
      reset()
      return base.prepare(context)
    },
  }
}

function armed(
  store: Store,
  drawn: number[],
  guardNoise = false,
  doubles: () => boolean = () => true,
) {
  let armed = false
  let noised = false
  const reset = () => {
    armed = false
    noised = false
    store.sent.length = 0
    store.delivered.length = 0
  }
  const firedAfterNoise: Invariant = {
    name: "fired-after-noise",
    rule: "SWARM-004",
    records: ["messages"],
    faults: [],
    control: { name: "unchanged", plant: (snapshot) => snapshot },
    check: () =>
      store.sent.length > 0 && !noised
        ? { holds: false, why: "fired before any noise" }
        : { holds: true },
  }
  const steps: Action[] = [
    {
      name: "arm",
      run: async (_, random) => {
        drawn.push(random.next())
        armed = true
      },
    },
    {
      name: "noise",
      run: async (_, random) => {
        drawn.push(random.next())
        noised = true
      },
    },
    {
      name: "fire",
      enabled: () => armed,
      run: async () => {
        store.sent.push(1)
        store.delivered.push(...(doubles() ? [1, 1] : [1]))
      },
    },
  ]
  return {
    reset,
    run: modelRun({
      name: "armed",
      rules: ["SWARM-004"],
      needs: [],
      world: { gateway: freshHarness(store, reset) },
      actions: steps,
      invariants: guardNoise ? [firedAfterNoise, deliveredOnce] : [deliveredOnce],
      envelope: { faults: [] },
      steps: 20,
    }),
  }
}

const armedSource = fileURLToPath(new URL("../swarm/stories/armed.ts", import.meta.url))

describe("shrinking and replaying a model run", { skip: worldless }, () => {
  const shrinking = (
    written: { file: string; text: string }[],
    source = armedSource,
  ) => ({
    reruns: 80,
    tries: 2,
    source,
    write: (file: string, text: string) => {
      written.push({ file, text })
      return `/out/shrunk/${file}`
    },
  })

  test("each live step draws from its own recorded seed, and the failure shrinks to the steps it needs, written as a story", async () => {
    const store: Store = { sent: [], delivered: [] }
    const drawn: number[] = []
    const { run: armedRun } = armed(store, drawn)
    const options = { chaos: chaos.quiet(), seed: 11, start, late }
    const explored = await exploreModel(armedRun, options)
    const recorded = explored.failure?.recorded ?? []
    const live = [...drawn]
    assert.deepEqual(
      live,
      recorded
        .filter((step) => "action" in step && step.action !== "fire")
        .map((step) => seededRandom(step.seed).next()),
    )
    assert.ok(new Set(recorded.map((step) => step.seed)).size === recorded.length)
    const written: { file: string; text: string }[] = []
    const cases = await shrinkFailure(armedRun, options, explored, shrinking(written))
    const failed = cases.find((entry) => entry.scenario === "delivered-at-most-once")
    assert.equal(failed?.result.status, "failed")
    const detail = failed?.result.status === "failed" ? (failed.result.detail ?? "") : ""
    assert.match(detail, /^trace:\n1\. /)
    assert.match(
      detail,
      /shrunk to 2 of \d+ steps \(no single step can go\):\n1\. arm\n2\. fire/,
    )
    assert.match(detail, /story: \/out\/shrunk\/armed-delivered-at-most-once-11\.ts/)
    assert.equal(written.length, 1)
    const lines = written[0].text.split("\n")
    assert.deepEqual(lines.slice(0, 6), [
      'import { replay, type TraceStep } from "../../src/index.ts"',
      'import run from "./armed.ts"',
      "",
      'const invariant = "delivered-at-most-once"',
      "",
      "const steps: readonly TraceStep[] = [",
    ])
    assert.deepEqual(lines.slice(8), [
      "]",
      "",
      "export default replay(run, invariant, steps)",
      "",
    ])
    const seeds = new Map(recorded.map((step) => [step.seed, step]))
    for (const [line, name] of [
      [lines[6], "arm"],
      [lines[7], "fire"],
    ] as const) {
      const match = /^ {2}\{ action: "(\w+)", seed: (\d+) \},$/.exec(line)
      assert.equal(match?.[1], name)
      assert.deepEqual(seeds.get(Number(match?.[2])), {
        action: name,
        seed: Number(match?.[2]),
      })
    }
  })

  test("no shrink runs when the failing world did not stop clean, or when replay does not reproduce the failure", async () => {
    const store: Store = { sent: [], delivered: [] }
    const { run: armedRun } = armed(store, [])
    let starts = 0
    const leaky: StartWorld = async (world) => {
      starts += 1
      const owned = await start(world)
      return {
        ...owned,
        stop: async () => ({
          ...(await owned.stop()),
          verdict: "fail" as const,
          problems: ["a leaked process"],
        }),
      }
    }
    const options = { chaos: chaos.quiet(), seed: 11, start: leaky, late }
    const explored = await exploreModel(armedRun, options)
    assert.equal(explored.failure, undefined)
    const written: { file: string; text: string }[] = []
    await shrinkFailure(armedRun, options, explored, shrinking(written))
    assert.equal(starts, 1)
    assert.equal(written.length, 0)

    let worlds = 0
    let doubled = true
    const { run: once } = armed(store, [], false, () => doubled)
    const firstWorldOnly: StartWorld = async (world) => {
      worlds += 1
      doubled = worlds === 1
      return start(world)
    }
    const flaky = { chaos: chaos.quiet(), seed: 11, start: firstWorldOnly, late }
    const failing = await exploreModel(once, flaky)
    assert.equal(failing.failure?.invariant, "delivered-at-most-once")
    const cases = await shrinkFailure(once, flaky, failing, shrinking(written))
    const failed = cases.find((entry) => entry.scenario === "delivered-at-most-once")
    const detail = failed?.result.status === "failed" ? (failed.result.detail ?? "") : ""
    assert.match(
      detail,
      /not shrunk: the recorded trace did not break delivered-at-most-once again in 2 replays, so no story was written/,
    )
    assert.equal(written.length, 0)
    assert.equal(worlds, 3)
  })

  test("a shrink keeps only candidates that break the same invariant, and an abort leaves it unsettled with the best so far", async () => {
    const store: Store = { sent: [], delivered: [] }
    const { run: guarded } = armed(store, [], true)
    const options = { chaos: chaos.quiet(), seed: 11, start, late }
    const explored = await exploreModel(guarded, options)
    assert.equal(explored.failure?.invariant, "delivered-at-most-once")
    const cases = await shrinkFailure(guarded, options, explored, shrinking([]))
    const failed = cases.find((entry) => entry.scenario === "delivered-at-most-once")
    const detail = failed?.result.status === "failed" ? (failed.result.detail ?? "") : ""
    assert.match(detail, /shrunk to 3 of \d+ steps \(no single step can go\)/)
    assert.match(detail, /\d\. noise/)
    const abort = new AbortController()
    let reruns = 0
    const stopping: StartWorld = async (world) => {
      reruns += 1
      if (reruns === 3) abort.abort()
      return start(world)
    }
    const stopped = await shrinkFailure(
      guarded,
      { ...options, start: stopping, abort: abort.signal },
      explored,
      shrinking([]),
    )
    const unsettled = stopped.find((entry) => entry.scenario === "delivered-at-most-once")
    const said =
      unsettled?.result.status === "failed" ? (unsettled.result.detail ?? "") : ""
    assert.match(said, /\(stopped after 3 reruns, not settled\)/)
    assert.equal(reruns, 3)
  })

  test("a replayed trace runs each action with its recorded seed, skips one not enabled, and fails while the failure reproduces", async () => {
    const store: Store = { sent: [], delivered: [] }
    const draws: number[] = []
    const { run: armedRun } = armed(store, draws)
    const steps = [
      { action: "fire", seed: 1 },
      { action: "arm", seed: 41 },
      { action: "noise", seed: 42 },
    ]
    const quiet = replay(armedRun, "delivered-at-most-once", steps)
    assert.equal(quiet.scenario, "delivered-at-most-once-replayed")
    assert.equal(quiet.rule, "SWARM-004")
    assert.deepEqual(
      await runStory(quiet, { chaos: chaos.quiet(), seed: 1, start, late }),
      {
        status: "passed",
      },
    )
    assert.deepEqual(draws, [seededRandom(41).next(), seededRandom(42).next()])
    const failing = replay(armedRun, "delivered-at-most-once", [
      { action: "arm", seed: 41 },
      { action: "fire", seed: 2 },
    ])
    const result = await runStory(failing, { chaos: chaos.quiet(), seed: 1, start, late })
    assert.equal(result.status, "failed")
    assert.match(
      result.status === "failed" ? result.message : "",
      /delivered-at-most-once broke at step 1/,
    )
    assert.throws(() => replay(armedRun, "no-such", steps), /no invariant named no-such/)
    const { run: guarded } = armed(store, [], true)
    const elsewhere = await runStory(
      replay(guarded, "delivered-at-most-once", [
        { action: "arm", seed: 41 },
        { action: "fire", seed: 2 },
      ]),
      { chaos: chaos.quiet(), seed: 1, start, late },
    )
    assert.match(
      elsewhere.status === "failed" ? elsewhere.message : "",
      /fired-after-noise \(SWARM-004, not the replayed delivered-at-most-once\) broke at step 1/,
    )
  })

  test("the story file loads beside its model run and is a check the runner can run", async () => {
    const folder = mkdtempSync(join(dirname(fileURLToPath(import.meta.url)), ".shrunk-"))
    try {
      const source = join(folder, "loaded.ts")
      writeFileSync(
        source,
        [
          'import { modelRun } from "../index.ts"',
          "export default modelRun({",
          '  name: "loaded",',
          '  rules: ["SWARM-004"],',
          "  needs: [],",
          '  actions: [{ name: "arm", run: async () => {} }],',
          "  invariants: [",
          "    {",
          '      name: "never-broken",',
          '      rule: "SWARM-004",',
          "      records: [],",
          "      faults: [],",
          '      control: { name: "c", plant: (snapshot) => snapshot },',
          "      check: () => ({ holds: true }),",
          "    },",
          "  ],",
          "  envelope: { faults: [] },",
          "})",
          "",
        ].join("\n"),
      )
      const story = join(folder, "loaded-never-broken-3.ts")
      writeFileSync(
        story,
        storyFile(source, "never-broken", [{ action: "arm", seed: 9 }]),
      )
      const loaded = await load({ path: story, area: "turns" })
      assert.equal(loaded.check.kind, "story")
      assert.equal((loaded.check as Story).scenario, "never-broken-replayed")
      assert.deepEqual(
        await runStory(loaded.check as Story, {
          chaos: chaos.quiet(),
          seed: 3,
          start,
          late,
        }),
        { status: "passed" },
      )
    } finally {
      rmSync(folder, { recursive: true, force: true })
    }
  })
})
