import { describe, expect, it } from "vitest"
import type { AccountKeyChange, AccountKeyStanding, CloudRefusal } from "../../cloud"
import {
  heldReducer,
  nothingHeld,
  type Held,
  type HeldEvent,
} from "../../cloud/model/held"
import { CloudRefused, mayHaveHappened, refusalOf } from "../../cloud/model/refusal"
import { makingView, newMaking, type MakingSession, type MakingView } from "./making"

type State = Held<AccountKeyStanding, AccountKeyChange>
type View = typeof makingView

interface World {
  readonly held: State
  readonly session: MakingSession
  readonly key: "none" | "elsewhere" | "here"
  readonly code: boolean
  readonly arrived: readonly string[]
  readonly applied: string | undefined
  readonly reading: boolean
  readonly sends: number
  readonly codes: number
  readonly retries: number
}

const create = { kind: "create" } as const
const lost: CloudRefusal = { kind: "unanswered" }
const standingOf = {
  none: { kind: "none" },
  elsewhere: { kind: "locked", devices: [] },
  here: { kind: "open", servers: "only_me", requests: [] },
} as const satisfies Record<World["key"], AccountKeyStanding>

const start = (key: World["key"], code: boolean): World => ({
  held: heldReducer(nothingHeld<AccountKeyStanding, AccountKeyChange>(), { type: "ask" }),
  session: newMaking,
  key,
  code,
  arrived: [],
  applied: undefined,
  reading: true,
  sends: 0,
  codes: 0,
  retries: 0,
})

function viewOf({ held, session }: World, view: View): MakingView {
  const { value, failed } = held.read
  return view(
    { value, refusal: failed === undefined ? undefined : refusalOf(failed) },
    held.change,
    session,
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
const sendsCreate = (world: World): World => ({
  ...hears(world, { type: "send", id: `${world.sends + 1}`, change: create }),
  session: { ...world.session, sent: true },
  sends: world.sends + 1,
})

function gatewayAnswers(world: World, id: string): readonly World[] {
  const refuse = (to: World, refusal: CloudRefusal) =>
    reads(hears(to, { type: "refuse", id, refusal }))
  if (world.applied === id) return [reads(hears(world, { type: "done", id }))]
  if (world.key !== "none") return [refuse(world, { kind: "changed_since" })]
  if (!world.code) return [refuse(world, { kind: "recovery_code_missing" })]
  const made: World = { ...world, key: "here", applied: id }
  return [
    reads(hears(made, { type: "done", id })),
    refuse(made, lost),
    refuse(world, lost),
    refuse(world, { kind: "signed_out" }),
    refuse(world, { kind: "not_allowed" }),
  ]
}

function next(world: World, view: View): readonly World[] {
  const all: World[] = []
  const { read, change } = world.held
  if (world.reading) {
    const seq = read.asked
    const behind = world.applied === undefined ? [] : [standingOf.none]
    all.push(
      ...[standingOf[world.key], ...behind].map((value) => ({
        ...hears(world, { type: "answer", seq, value }),
        reading: false,
      })),
      {
        ...hears(world, { type: "fail", seq, error: new CloudRefused(lost) }),
        reading: false,
      },
    )
  }
  if (change.kind === "sending") all.push(...gatewayAnswers(world, change.id))
  if (world.key === "none") all.push({ ...world, key: "elsewhere" })
  const shown = viewOf(world, view)
  if (shown.kind === "send") return [sendsCreate(world)]
  if (shown.kind === "make_code")
    for (const code of [true, false])
      all.push(
        sendsCreate({
          ...world,
          code,
          codes: world.codes + 1,
          session: { sent: true, codeMade: true },
        }),
      )
  if (shown.kind === "problem" && world.retries < 3) {
    const pressed = { ...world, retries: world.retries + 1 }
    if (shown.again === "read") all.push(reads(pressed))
    if (shown.again === "send") all.push(sendsCreate(pressed))
    if (shown.again === "retry") all.push(hears(pressed, { type: "retry" }))
  }
  return all
}

function faults(world: World, view: View): readonly string[] {
  const { read, change } = world.held
  const shown = viewOf(world, view)
  const found: string[] = []
  if (shown.kind === "ready" && world.key !== "here") found.push("ready without a key")
  if (shown.kind === "working" && !world.reading && change.kind !== "sending")
    found.push("waits for nothing")
  if (shown.kind === "send" && (world.sends > 0 || read.value?.kind !== "none"))
    found.push("sends unasked")
  if (world.codes > 1) found.push("asks for a second code")
  if (shown.kind === "make_code" && world.codes > 0) found.push("asks for a second code")
  if (
    change.kind === "unsure" &&
    mayHaveHappened(change.refusal) &&
    read.value?.kind === "none" &&
    !(shown.kind === "problem" && shown.again === "retry")
  )
    found.push("drops a lost answer")
  return found
}

function explore(view: View) {
  const waiting = [
    start("none", false),
    start("none", true),
    start("elsewhere", true),
    start("here", true),
  ]
  const seen = new Set<string>()
  const found = new Set<string>()
  const shown = new Set<string>()
  for (let world = waiting.pop(); world; world = waiting.pop()) {
    const id = JSON.stringify(world, (key, value: unknown) =>
      key === "failed" && value !== undefined ? refusalOf(value).kind : value,
    )
    if (seen.has(id)) continue
    seen.add(id)
    shown.add(viewOf(world, view).kind)
    for (const fault of faults(world, view)) found.add(fault)
    if (found.size > 0 && view !== makingView) return { found, shown, states: seen.size }
    waiting.push(...next(world, view))
  }
  return { found, shown, states: seen.size }
}

describe("making the account key", () => {
  it("ACCOUNTKEY-011 every-order: ends with a key here, a way on, or a reason", () => {
    const { found, shown, states } = explore(makingView)
    expect([...found]).toEqual([])
    expect([...shown].sort()).toEqual(
      ["make_code", "open_here", "problem", "ready", "send", "working"].sort(),
    )
    expect(states).toBeGreaterThan(500)
  })

  it.each<[string, View]>([
    [
      "sends unasked",
      (heard, change, session) => makingView(heard, change, { ...session, sent: false }),
    ],
    [
      "asks for a second code",
      (heard, change, session) =>
        makingView(heard, change, { ...session, codeMade: false }),
    ],
    [
      "drops a lost answer",
      (heard, change, session) =>
        makingView(heard, change.kind === "unsure" ? { kind: "none" } : change, session),
    ],
    [
      "ready without a key",
      (heard, change, session) =>
        change.kind === "confirming"
          ? { kind: "ready" }
          : change.kind === "refused" && change.refusal.kind === "changed_since"
            ? { kind: "ready" }
            : makingView(heard, change, session),
    ],
  ])("ACCOUNTKEY-011 is-caught: a step that %s", (fault, view) => {
    expect([...explore(view).found]).toContain(fault)
  })
})
