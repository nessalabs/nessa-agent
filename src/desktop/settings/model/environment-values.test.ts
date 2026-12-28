import { describe, expect, it } from "vitest"
import { checkReachable, type Invariant } from "../../model/check-reachable"
import {
  environmentNote,
  missedBy,
  readField,
  stepEnvironments,
  type EnvironmentEvent,
  type EnvironmentRecord,
  type EnvironmentRecords,
  type EnvironmentRequest,
  type EnvironmentStep,
} from "./environment-values"

interface Pair {
  readonly x: number
  readonly y: number
}

interface Sent {
  readonly request: EnvironmentRequest<Pair>
  readonly answer?: Pair | "failed"
}

interface World {
  readonly record: EnvironmentRecord<Pair> | undefined
  readonly truth: Pair
  readonly wanted: Partial<Pair>
  readonly sent: readonly Sent[]
  readonly most: number
}

type Action =
  | { readonly do: "list"; readonly online: boolean }
  | { readonly do: "change"; readonly patch: Partial<Pair> }
  | {
      readonly do: "serve"
      readonly at: number
      readonly kept: boolean
      readonly ok: boolean
    }
  | { readonly do: "deliver"; readonly at: number }
  | { readonly do: "read-again" }
  | { readonly do: "leave" }

type Step = (
  records: EnvironmentRecords<Pair>,
  event: EnvironmentEvent<Pair>,
) => EnvironmentStep<Pair>

const id = "a"
const recordsOf = (world: World): EnvironmentRecords<Pair> =>
  world.record ? new Map([[id, world.record]]) : new Map()

function send(world: World, step: Step, event: EnvironmentEvent<Pair>): World {
  const { records, requests } = step(recordsOf(world), event)
  const sent: readonly Sent[] = [
    ...world.sent,
    ...requests.map((request) => ({ request })),
  ]
  const changes = sent.filter(
    (each) => each.request.kind === "change" && each.answer === undefined,
  )
  return {
    ...world,
    record: records.get(id),
    sent,
    most: Math.max(world.most, changes.length),
  }
}

const cutOff = (each: Sent): Sent =>
  each.answer === undefined ? { ...each, answer: "failed" } : each

const act =
  (step: Step) =>
  (world: World, action: Action): World | undefined => {
    switch (action.do) {
      case "leave": {
        const next = send(world, step, { kind: "listed", environments: [], issued: 0 })
        return { ...next, wanted: {}, sent: next.sent.map(cutOff) }
      }
      case "list": {
        const next = send(world, step, {
          kind: "listed",
          environments: [{ id, online: action.online }],
          issued: Math.max(0, ...world.sent.map((each) => each.request.token)),
        })
        return action.online
          ? next
          : {
              ...next,
              sent: next.sent.map(cutOff),
            }
      }
      case "change":
        return send({ ...world, wanted: { ...world.wanted, ...action.patch } }, step, {
          kind: "changed",
          ids: [id],
          patch: action.patch,
        })
      case "read-again":
        return send(world, step, { kind: "read-again" })
      case "serve": {
        const each = world.sent[action.at]
        const truth =
          each.request.kind === "change" && action.kept
            ? { ...world.truth, ...each.request.patch }
            : world.truth
        return {
          ...world,
          truth,
          sent: world.sent.map((sent, at) =>
            at === action.at ? { ...sent, answer: action.ok ? truth : "failed" } : sent,
          ),
        }
      }
      case "deliver": {
        const { request, answer } = world.sent[action.at]
        if (answer === undefined) return undefined
        const rest = { ...world, sent: world.sent.filter((_, at) => at !== action.at) }
        return send(
          rest,
          step,
          answer === "failed"
            ? { kind: "failed", id, token: request.token }
            : { kind: "answered", id, token: request.token, value: answer },
        )
      }
    }
  }

const patches: readonly Partial<Pair>[] = [{ x: 0 }, { x: 1 }, { y: 1 }]

function actions(world: World): readonly Action[] {
  const roomy = world.sent.length < 2
  return [
    ...(roomy ? [true, false].map((online) => ({ do: "list" as const, online })) : []),
    ...(roomy && world.record
      ? patches.map((patch) => ({ do: "change" as const, patch }))
      : []),
    ...(roomy ? [{ do: "read-again" as const }] : []),
    ...(world.record ? [{ do: "leave" as const }] : []),
    ...world.sent.flatMap((each, at): Action[] => {
      if (each.answer !== undefined) return [{ do: "deliver", at }]
      const served: Action[] = [{ do: "serve", at, kept: true, ok: true }]
      served.push({ do: "serve", at, kept: false, ok: false })
      if (each.request.kind === "change")
        served.push({ do: "serve", at, kept: true, ok: false })
      return served
    }),
  ]
}

const key = (world: World) => {
  const token = world.record?.token ?? 0
  return JSON.stringify({
    ...world,
    record: world.record && { ...world.record, token: 0 },
    sent: world.sent.map((each) => ({
      ...each,
      request: { ...each.request, token: each.request.token === token },
    })),
  })
}

const settled = (world: World) => world.sent.length === 0 && world.record?.online === true

const invariants: readonly Invariant<World, Action>[] = [
  {
    name: "one-change-at-a-time",
    check: (world) => world.most <= 1,
  },
  {
    name: "settled-value-is-the-kept-one",
    check: (world) =>
      !settled(world) ||
      world.record?.value === undefined ||
      JSON.stringify(world.record.value) === JSON.stringify(world.truth),
  },
  {
    name: "nothing-left-waiting",
    check: (world) =>
      world.sent.length > 0 ||
      !world.record ||
      !(world.record.flight || world.record.waiting || world.record.reading),
  },
  {
    name: "held-or-named-as-missed",
    check: (world) =>
      !settled(world) ||
      (["x", "y"] as const).every(
        (field) =>
          !Object.hasOwn(world.wanted, field) ||
          world.truth[field] === world.wanted[field] ||
          world.record?.missed?.[field] === world.wanted[field],
      ),
  },
  {
    name: "missed-is-really-missing",
    check: (world) =>
      !settled(world) ||
      world.record?.value === undefined ||
      (["x", "y"] as const).every(
        (field) =>
          !Object.hasOwn(world.record?.missed ?? {}, field) ||
          world.record?.missed?.[field] !== world.truth[field],
      ),
  },
]

const start: World = {
  record: { online: true, token: 0, reading: false, value: { x: 0, y: 0 } },
  truth: { x: 0, y: 0 },
  wanted: {},
  sent: [],
  most: 0,
}

const explore = (step: Step) =>
  checkReachable<World, Action>({
    initial: start,
    actions,
    step: act(step),
    key,
    invariants,
    maxStates: 400_000,
  })

const alter =
  (
    change: (
      before: EnvironmentRecord<Pair>,
      after: EnvironmentRecord<Pair>,
      event: EnvironmentEvent<Pair>,
    ) => EnvironmentRecord<Pair>,
  ): Step =>
  (records, event) => {
    const step = stepEnvironments(records, event)
    const before = records.get(id)
    const after = step.records.get(id)
    if (!before || !after) return step
    return { ...step, records: new Map([[id, change(before, after, event)]]) }
  }

describe("stepEnvironments", () => {
  it("[SETENV-002|property] holds in every reachable state of one environment and its requests", () => {
    const result = explore(stepEnvironments)
    expect(result.violation).toBeUndefined()
    expect(result.truncated).toBe(false)
    expect(result.visited).toBeGreaterThan(500)
  })

  const broken: readonly { name: string; caught: string; step: Step }[] = [
    {
      name: "an old answer is taken",
      caught: "one-change-at-a-time",
      step: (records, event) =>
        stepEnvironments(
          records,
          event.kind === "answered"
            ? { ...event, token: records.get(id)?.token ?? 0 }
            : event,
        ),
    },
    {
      name: "a failed save is forgotten",
      caught: "held-or-named-as-missed",
      step: alter((before, after, event) =>
        event.kind === "failed" ? { ...after, missed: before.missed } : after,
      ),
    },
    {
      name: "a waiting change is dropped",
      caught: "held-or-named-as-missed",
      step: alter((before, after, event) =>
        event.kind === "changed" && before.flight
          ? { ...after, waiting: undefined }
          : after,
      ),
    },
    {
      name: "a missed change stays named after it lands",
      caught: "missed-is-really-missing",
      step: alter((before, after, event) =>
        event.kind === "answered" ? { ...after, missed: before.missed } : after,
      ),
    },
    {
      name: "request numbers start over when an environment comes back",
      caught: "settled-value-is-the-kept-one",
      step: (records, event) =>
        stepEnvironments(
          records,
          event.kind === "listed" ? { ...event, issued: 0 } : event,
        ),
    },
    {
      name: "changes overlap",
      caught: "one-change-at-a-time",
      step: (records, event) => {
        const record = records.get(id)
        return stepEnvironments(
          event.kind === "changed" && record
            ? new Map([[id, { ...record, flight: undefined }]])
            : records,
          event,
        )
      },
    },
  ]
  it.each(broken)("negative control: $name", ({ caught, step }) => {
    expect(explore(step).violation?.invariant).toBe(caught)
  })

  it("[SETENV-002|property] changes the chosen environments and no other", () => {
    const { records } = stepEnvironments<Pair>(new Map(), {
      kind: "listed",
      environments: ["a", "b", "c"].map((each) => ({ id: each, online: each !== "c" })),
      issued: 0,
    })
    for (const ids of [["a"], ["b"], ["a", "b", "c"]]) {
      const step = stepEnvironments(records, { kind: "changed", ids, patch: { x: 1 } })
      expect(step.requests.map((each) => each.id)).toEqual(
        ids.filter((each) => each !== "c"),
      )
      for (const [each, record] of step.records)
        if (!ids.includes(each)) expect(record).toBe(records.get(each))
      expect(missedBy(step.records, undefined, "x")).toEqual(
        ids.filter((each) => each === "c"),
      )
    }
  })
})

const names: Readonly<Record<string, string>> = {
  a: "This Mac",
  b: "Cloud box",
  c: "Acme",
}
const nameOf = (each: string) => names[each]

describe("readField", () => {
  const kinds: readonly EnvironmentRecord<Pair>[] = [
    { online: true, token: 1, reading: false, value: { x: 0, y: 0 } },
    { online: true, token: 1, reading: false, value: { x: 1, y: 0 } },
    { online: true, token: 1, reading: false, value: { x: 0, y: 0 }, flight: { x: 1 } },
    { online: true, token: 1, reading: true },
    { online: true, token: 1, reading: false },
    { online: false, token: 1, reading: false },
  ]
  const shown = (record: EnvironmentRecord<Pair>) =>
    record.online && record.value ? { ...record.value, ...record.flight }.x : undefined

  it("[SETENV-003|property] shows a value only when every environment that answered holds it", () => {
    for (const a of kinds)
      for (const b of kinds)
        for (const c of kinds) {
          const records = new Map([
            ["a", a],
            ["b", b],
            ["c", c],
          ])
          const held = [a, b, c].map(shown).filter((each) => each !== undefined)
          const all = readField(records, undefined, "x", "a")
          expect(all.kind === "same").toBe(new Set(held).size === 1)
          expect(all.kind === "different").toBe(new Set(held).size > 1)
          if (all.kind === "same")
            expect(all).toMatchObject({ value: held[0], onlyHere: false })
          if (all.kind === "different") {
            const base = held[0]
            expect(all.ids).toEqual(
              [...records]
                .filter(
                  ([, record]) => shown(record) !== undefined && shown(record) !== base,
                )
                .map(([each]) => each),
            )
          }
          const one = readField(records, "b", "x", "a")
          expect(one.kind === "same").toBe(shown(b) !== undefined)
          if (one.kind === "same") {
            const others = [a, c].map(shown).filter((each) => each !== undefined)
            expect(one.onlyHere).toBe(
              others.length > 0 && !others.includes(shown(b) ?? -1),
            )
          }
          expect(one.kind === "offline").toBe(!b.online)
        }
  })

  it("names what differs and what missed a change, each once", () => {
    const different = { kind: "different", ids: ["b", "c"] } as const
    expect(environmentNote(different, [], undefined, nameOf)).toBe(
      "Different on Cloud box and Acme.",
    )
    expect(environmentNote(different, ["b"], undefined, nameOf)).toBe(
      "Different on Acme. Cloud box missed this change.",
    )
    expect(
      environmentNote({ kind: "same", value: 1, onlyHere: true }, [], "b", nameOf),
    ).toBe("Only on Cloud box.")
    expect(environmentNote({ kind: "offline" }, [], "b", nameOf)).toBeUndefined()
    expect(
      environmentNote({ kind: "same", value: 1, onlyHere: false }, [], undefined, nameOf),
    ).toBeUndefined()
  })
})
