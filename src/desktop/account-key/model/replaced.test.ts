import { describe, expect, it } from "vitest"
import type { AccountKeyChange, AccountKeyStanding, CloudRefusal } from "../../cloud"
import {
  heldReducer,
  nothingHeld,
  type Held,
  type HeldEvent,
} from "../../cloud/model/held"
import { CloudRefused, mayHaveHappened, refusalOf } from "../../cloud/model/refusal"
import {
  askingReplacedReducer,
  newCodeView,
  notAsking,
  replacedView,
  type AskingReplaced,
  type AskingReplacedEvent,
  type NewCodeStep,
  type NewCodeView,
  type ReplacedStep,
  type ReplacedView,
} from "./replaced"

type Step = ReplacedStep | NewCodeStep
type Shown = ReplacedView | NewCodeView
type View = (
  heard: Parameters<typeof replacedView>[0],
  change: Parameters<typeof replacedView>[1],
  step: Step,
) => Shown

interface World {
  readonly held: Held<AccountKeyStanding, AccountKeyChange>
  readonly step: Step
  readonly key: AccountKeyStanding
  readonly before: AccountKeyStanding | undefined
  readonly applied: string | undefined
  readonly agreed: readonly number[]
  readonly accepted: number | undefined
  readonly reading: boolean
  readonly sends: number
  readonly retries: number
}

const lost: CloudRefusal = { kind: "unanswered" }
const open = { kind: "open", servers: "only_me", requests: [] } as const
const locked = { kind: "locked", version: 1, devices: [] } as const
const waits = { ...open, codeWaits: true } as const
const replaced = (version: number) => ({ kind: "replaced", version }) as const

const start = (key: AccountKeyStanding, step: Step): World => ({
  held: heldReducer(nothingHeld<AccountKeyStanding, AccountKeyChange>(), { type: "ask" }),
  step,
  key,
  before: undefined,
  applied: undefined,
  agreed: [],
  accepted: undefined,
  reading: true,
  sends: 0,
  retries: 0,
})

function shownIn({ held, step }: World, view: View): Shown {
  const { value, failed } = held.read
  return view(
    { value, refusal: failed === undefined ? undefined : refusalOf(failed) },
    held.change,
    step,
  )
}

const hears = (
  world: World,
  ...events: HeldEvent<AccountKeyStanding, AccountKeyChange>[]
): World => ({ ...world, held: events.reduce(heldReducer, world.held) })
const reads = (world: World): World => ({
  ...hears(world, { type: "ask" }),
  reading: true,
})
const becomes = (world: World, key: AccountKeyStanding): World => ({
  ...world,
  key,
  before: world.key,
})
const sends = (world: World, change: AccountKeyChange): World => ({
  ...hears(
    world,
    ...(world.held.change.kind === "unsure" ? [{ type: "dismiss" } as const] : []),
    { type: "send", id: `${world.sends + 1}`, change },
  ),
  sends: world.sends + 1,
})

function results(world: World, change: AccountKeyChange): readonly World[] {
  const { key } = world
  if (change.kind === "accept_replaced")
    return key.kind === "replaced" && key.version === change.version
      ? [open, locked].map((to) => ({
          ...becomes(world, to),
          accepted: change.version,
        }))
      : []
  if (change.kind === "use_recovery_code" && key.kind === "replaced")
    return [becomes(world, open)]
  if (change.kind === "replace_code" && key.kind === "open") return [becomes(world, open)]
  return []
}

function gatewayAnswers(world: World): readonly World[] {
  const { change } = world.held
  if (change.kind !== "sending") return []
  const { id } = change
  const refuse = (to: World, refusal: CloudRefusal) =>
    reads(hears(to, { type: "refuse", id, refusal }))
  const done = (to: World) => reads(hears(to, { type: "done", id }))
  if (world.applied === id) return [done(world), refuse(world, lost)]
  return [
    ...results(world, change.change).flatMap((to) => {
      const applied = { ...to, applied: id }
      return [done(applied), refuse(applied, lost)]
    }),
    refuse(world, lost),
    refuse(world, { kind: "not_allowed" }),
    ...("code" in change.change || "old" in change.change
      ? [refuse(world, { kind: "wrong_code" })]
      : []),
  ]
}

function presses(world: World, shown: Shown): readonly World[] {
  const { step } = world
  if (!("busy" in shown) || shown.busy) return []
  if (shown.again !== undefined) {
    if (world.retries > 1) return []
    const pressed = { ...world, retries: world.retries + 1 }
    return [shown.again === "read" ? reads(pressed) : hears(pressed, { type: "retry" })]
  }
  if (world.sends > 2) return []
  const to = (next: Step) => ({ ...hears(world, { type: "dismiss" }), step: next })
  if ("version" in shown) {
    const { version } = shown
    return shown.kind === "code"
      ? [to("ask"), sends(world, { kind: "use_recovery_code", code: "code" })]
      : [
          to("code"),
          {
            ...sends(world, { kind: "accept_replaced", version }),
            step: "ask",
            agreed: [...world.agreed, version],
          },
        ]
  }
  return [
    to(step === "lost" ? "old_code" : "lost"),
    sends(world, {
      kind: "replace_code",
      old: step === "lost" ? "lost" : { typed: "code" },
    }),
  ]
}

function next(world: World, view: View): readonly World[] {
  const all: World[] = [...gatewayAnswers(world), ...presses(world, shownIn(world, view))]
  const { read } = world.held
  if (world.reading) {
    const seq = read.asked
    const behind = world.before === undefined ? [] : [world.before]
    all.push(
      ...[world.key, ...behind].map((value) => ({
        ...hears(world, { type: "answer", seq, value }),
        reading: false,
      })),
      {
        ...hears(world, { type: "fail", seq, error: new CloudRefused(lost) }),
        reading: false,
      },
    )
  } else if (world.key !== read.value) all.push(reads(world))
  if (world.key.kind === "replaced" && world.key.version === 2)
    all.push(becomes(world, replaced(3)))
  return all
}

function faults(world: World, view: View): readonly string[] {
  const { read, change } = world.held
  const shown = shownIn(world, view)
  const found: string[] = []
  const settled =
    read.value !== undefined &&
    read.value.kind !== "replaced" &&
    !("codeWaits" in read.value)
  if (["done", "open_here"].includes(shown.kind) && !settled)
    found.push("leaves before it is settled")
  if ("busy" in shown && settled) found.push("goes on asking")
  if (world.accepted !== undefined && !world.agreed.includes(world.accepted))
    found.push("says yes to a key nobody was asked about")
  if (
    "version" in shown &&
    (read.value?.kind !== "replaced" || shown.version !== read.value.version)
  )
    found.push("asks about an older key")
  if (
    (shown.kind === "reading" || ("busy" in shown && shown.busy)) &&
    !world.reading &&
    change.kind !== "sending"
  )
    found.push("waits for nothing")
  if ("busy" in shown && change.kind === "unsure" && shown.again !== "change") {
    const about = change.change
    const isOver =
      about.kind === "accept_replaced" &&
      "version" in shown &&
      about.version !== shown.version
    if (mayHaveHappened(change.refusal) && !isOver) found.push("drops a lost answer")
  }
  if (
    "version" in shown &&
    shown.again === "change" &&
    change.kind === "unsure" &&
    change.change.kind === "accept_replaced" &&
    change.change.version !== shown.version
  )
    found.push("sends an older yes again")
  if (
    "alert" in shown &&
    shown.alert === undefined &&
    (change.kind === "refused" || change.kind === "unsure")
  )
    found.push("says nothing about a refusal")
  return found
}

function sameAs({ held: { read, change }, ...world }: World): string {
  const { from, shown, asked, value, failed } = read
  return JSON.stringify({
    ...world,
    change,
    value,
    failed: failed === undefined ? "" : refusalOf(failed).kind,
    counts: Math.max(from - asked, shown + 1 - asked, 0),
  })
}

function explore(first: World, view: View, until?: string) {
  const waiting = [first]
  const seen = new Set<string>()
  const found = new Set<string>()
  const shown = new Set<string>()
  for (const world of waiting) {
    const id = sameAs(world)
    if (seen.has(id)) continue
    seen.add(id)
    shown.add(shownIn(world, view).kind)
    for (const fault of faults(world, view)) found.add(fault)
    if (until && found.has(until)) break
    waiting.push(...next(world, view))
  }
  return { found: [...found], shown: [...shown].sort(), states: seen.size }
}

const asksWhoItWas: View = (heard, change, step) =>
  replacedView(heard, change, step as ReplacedStep)
const usesNewCode: View = (heard, change, step) =>
  newCodeView(heard, change, step as NewCodeStep)
const wasReplaced = start(replaced(2), "ask")
const hasNewCode = start(waits, "old_code")

describe("a key somebody replaced", () => {
  it("ACCOUNTKEY-014 every-order: a yes counts only for the key on the screen", () => {
    const { found, shown, states } = explore(wasReplaced, asksWhoItWas)
    expect(found).toEqual([])
    expect(shown).toEqual(["ask", "code", "done", "open_here", "reading", "unread"])
    expect(states).toBeGreaterThan(1_000)
  })

  it.each<[string, View]>([
    [
      "sends an older yes again",
      (heard, change, step) => {
        const shown = asksWhoItWas(heard, change, step)
        return "version" in shown && change.kind === "unsure"
          ? { ...shown, again: "change" }
          : shown
      },
    ],
    [
      "drops a lost answer",
      (heard, change, step) =>
        asksWhoItWas(heard, change.kind === "unsure" ? { kind: "none" } : change, step),
    ],
    [
      "leaves before it is settled",
      (heard, change, step) =>
        change.kind === "confirming"
          ? { kind: "done" }
          : asksWhoItWas(heard, change, step),
    ],
    [
      "asks about an older key",
      (heard, change, step) => {
        const shown = asksWhoItWas(heard, change, step)
        return "version" in shown ? { ...shown, version: 2 } : shown
      },
    ],
    [
      "waits for nothing",
      (heard, change, step) =>
        asksWhoItWas({ ...heard, refusal: undefined }, change, step),
    ],
  ])("ACCOUNTKEY-014 is-caught: a question that %s", (fault, view) => {
    expect(explore(wasReplaced, view, fault).found).toContain(fault)
  })
})

describe("a new recovery code that waits", () => {
  it("ACCOUNTKEY-015 every-order: ends only when the new code is in place", () => {
    const { found, shown, states } = explore(hasNewCode, usesNewCode)
    expect(found).toEqual([])
    expect(shown).toEqual(["done", "lost", "old_code", "reading", "unread"])
    expect(states).toBeGreaterThan(200)
  })

  it.each<[string, View]>([
    [
      "leaves before it is settled",
      (heard, change, step) =>
        change.kind === "confirming"
          ? { kind: "done" }
          : usesNewCode(heard, change, step),
    ],
    [
      "drops a lost answer",
      (heard, change, step) =>
        usesNewCode(heard, change.kind === "unsure" ? { kind: "none" } : change, step),
    ],
    [
      "waits for nothing",
      (heard, change, step) =>
        usesNewCode({ ...heard, refusal: undefined }, change, step),
    ],
  ])("ACCOUNTKEY-015 is-caught: a dialog that %s", (fault, view) => {
    expect(explore(hasNewCode, view, fault).found).toContain(fault)
  })
})

describe("when the question comes up by itself", () => {
  it("ACCOUNTKEY-014 asks-once: once for each key, and never beside another one", () => {
    const events: readonly AskingReplacedEvent[] = [
      ...[2, 3].flatMap((version) => [
        { type: "replaced" as const, version },
        { type: "closed_elsewhere" as const, version },
      ]),
      { type: "closed_elsewhere", version: undefined },
      { type: "opened_elsewhere" },
      { type: "not_replaced" },
      { type: "signed_out" },
      { type: "close" },
    ]
    const seen = new Map<string, AskingReplaced>([["", notAsking]])
    for (const state of seen.values())
      for (const event of events) {
        if (event.type === "opened_elsewhere" && state.elsewhere > 1) continue
        if (event.type === "closed_elsewhere" && state.elsewhere === 0) continue
        if (event.type === "close" && !state.showing) continue
        const next = askingReplacedReducer(state, event)
        const shows = (version: number) =>
          askingReplacedReducer(next, { type: "replaced", version }).showing
        const { elsewhere, showing, version, putOff } = next
        if (elsewhere > 0) {
          expect(showing).toBe(false)
          expect(shows(2) || shows(3)).toBe(false)
        } else {
          if (version !== undefined && version > (putOff ?? 0)) expect(showing).toBe(true)
          if (event.type === "close" && version !== undefined)
            expect(shows(version)).toBe(false)
          if (event.type === "closed_elsewhere" && event.version !== undefined) {
            expect(shows(4)).toBe(true)
            if (version !== undefined && version <= event.version)
              expect(showing).toBe(false)
            if (!showing) expect(shows(event.version)).toBe(false)
          }
          if (["signed_out", "not_replaced"].includes(event.type))
            expect(shows(2)).toBe(true)
        }
        if (event.type === "signed_out") expect(showing).toBe(false)
        seen.set(JSON.stringify(next), next)
      }
    expect(seen.size).toBeGreaterThan(20)
  })
})
