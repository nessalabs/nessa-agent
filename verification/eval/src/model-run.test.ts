import assert from "node:assert/strict"
import { describe, test } from "node:test"
import type {
  Action,
  FaultKind,
  HarnessVariant,
  Invariant,
  RecordRow,
  RecordSnapshot,
} from "./api.ts"
import { chaos } from "./chaos.ts"
import { systemCapabilityEnv } from "./capabilities.ts"
import { controlCaught, modelRun, runModel } from "./model-run.ts"
import { systemProcesses } from "./process.ts"
import type { StartWorld } from "./story.ts"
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

  test("envelope faults add the capabilities that drive them", () => {
    const check = modelRun({
      name: "x",
      rules: ["SWARM-004"],
      needs: [],
      actions: actions({ sent: [], delivered: [] }),
      invariants: [],
      envelope: { faults: ["proxyDelay", "restart"] },
    })
    assert.deepEqual(check.needs, ["fault.proxy", "fault.kill"])
  })

  test(
    "one case per reached (rule, scenario) and one per invariant, all passing on a clean run",
    { skip: worldless },
    async () => {
      const store: Store = { sent: [], delivered: [] }
      const cases = await runModel(run(store), { chaos: chaos.quiet(), seed: 7, start })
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
    "invariants the run never evaluated are unknown, not passed; negative control: on a clean run they pass",
    { skip: worldless },
    async () => {
      const holds = (name: string): Invariant => ({
        name,
        rule: "SWARM-004",
        records: ["messages"],
        faults: [],
        control: { name: `${name}-control`, plant: (snapshot) => snapshot },
        check: () => ({ holds: true }),
      })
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
              entry.result.status === "unknown"
                ? entry.result.reason
                : entry.result.status,
            ]),
        )
      const broken = await runModel(shaped({ sent: [], delivered: [] }, breaks), {
        chaos: chaos.quiet(),
        seed: 7,
        start,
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
        "after-the-break": `not checked: run stopped at step ${step}`,
        "at-the-end": `not checked: run stopped at step ${step}`,
      })
      const clean = await runModel(shaped({ sent: [], delivered: [] }, deliveredOnce), {
        chaos: chaos.quiet(),
        seed: 7,
        start,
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
          rules: ["SWARM-001"],
          needs: [],
          world: { gateway: harness({ sent: [], delivered: [] }) },
          actions: [step],
          invariants: [],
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
        abort: deadline.signal,
      })
      await new Promise((resolve) => setTimeout(resolve, 50))
      assert.equal(stopped.taken(), 3)
      assert.ok(cases.every((entry) => entry.result.status === "failed"))
      const free = counted()
      await runModel(free.check, { chaos: chaos.quiet(), seed: 7, start })
      assert.equal(free.taken(), 10)
    },
  )

  test("the same seed draws the same actions", { skip: worldless }, async () => {
    const first: Store = { sent: [], delivered: [] }
    const second: Store = { sent: [], delivered: [] }
    await runModel(run(first), { chaos: chaos.quiet(), seed: 11, start })
    await runModel(run(second), { chaos: chaos.quiet(), seed: 11, start })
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
})
