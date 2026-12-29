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
  readonly applied: string | undefined
  readonly reading: boolean
  readonly opening: boolean
  readonly vaultHere: boolean
  readonly ended: boolean
  readonly sends: number
  readonly codes: number
  readonly retries: number
  readonly mayStart: boolean
}

const create = { kind: "create" } as const
const lost: CloudRefusal = { kind: "unanswered" }
const standingOf = {
  none: { kind: "none" },
  elsewhere: { kind: "locked", version: 1, devices: [] },
  here: { kind: "open", servers: "only_me", requests: [] },
} as const satisfies Record<World["key"], AccountKeyStanding>

const start = (key: World["key"], code: boolean, vaultHere = true): World => ({
  held: heldReducer(nothingHeld<AccountKeyStanding, AccountKeyChange>(), { type: "ask" }),
  session: newMaking,
  key,
  code,
  applied: undefined,
  reading: true,
  opening: false,
  vaultHere,
  ended: false,
  sends: 0,
  codes: 0,
  retries: 0,
  mayStart: true,
})

function viewOf({ held, session, opening, vaultHere }: World, view: View): MakingView {
  const { value, failed } = held.read
  return view(
    { value, refusal: failed === undefined ? undefined : refusalOf(failed) },
    held.change,
    session,
    { opening, vaultHere },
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
const asksToSend = (world: World, session: MakingSession): World => ({
  ...world,
  session,
  opening: true,
  mayStart: false,
})
function vaultAnswers(world: World): readonly World[] {
  const opened = { ...world, opening: false }
  return [
    {
      ...hears(opened, { type: "send", id: `${world.sends + 1}`, change: create }),
      sends: world.sends + 1,
    },
    { ...opened, ended: true },
  ]
}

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
  if (shown.kind === "make_code" && world.session.code === "unasked")
    return [{ ...world, session: { ...world.session, code: "asked" } }]
  if (world.opening) return [...all, ...vaultAnswers(world)]
  if (shown.kind === "tell")
    return [
      ...all,
      { ...world, session: { ...world.session, told: true } },
      { ...world, ended: true },
    ]
  if (shown.kind === "send") return [asksToSend(world, { ...world.session, sent: true })]
  if (shown.kind === "make_code")
    for (const code of [true, false])
      all.push({
        ...asksToSend(world, { nessaHelps: false, told: true, sent: true, code: "made" }),
        code,
        codes: world.codes + 1,
      })
  if (shown.kind === "problem" && world.retries < 2) {
    const pressed = { ...world, retries: world.retries + 1 }
    if (shown.again === "read")
      all.push(
        change.kind === "refused"
          ? reads({
              ...hears(pressed, { type: "dismiss" }),
              session: { ...world.session, sent: false },
              mayStart: true,
            })
          : reads(pressed),
      )
    if (shown.again === "send") all.push(asksToSend(pressed, world.session))
    if (shown.again === "retry") all.push(hears(pressed, { type: "retry" }))
  }
  return all
}

function faults(world: World, view: View): readonly string[] {
  const { read, change } = world.held
  const shown = viewOf(world, view)
  const found: string[] = []
  if (shown.kind === "ready" && world.key !== "here") found.push("ready without a key")
  if (
    shown.kind === "working" &&
    !world.reading &&
    !world.opening &&
    change.kind !== "sending"
  )
    found.push("waits for nothing")
  if (shown.kind === "send" && (!world.mayStart || read.value?.kind !== "none"))
    found.push("sends unasked")
  if (world.sends > 0 && !world.session.told) found.push("makes a key without a word")
  if (shown.kind === "make_code" && world.codes > 0) found.push("asks for a second code")
  if (shown.kind === "make_code" && !world.vaultHere)
    found.push("makes a code in the wrong vault")
  if (world.session.code === "asked" && shown.kind !== "make_code")
    found.push("takes the code away")
  if (
    shown.kind === "problem" &&
    read.failed === undefined &&
    (world.opening || (change.kind === "none" && world.sends === 0))
  )
    found.push("says it failed before it was tried")
  if (
    change.kind === "unsure" &&
    mayHaveHappened(change.refusal) &&
    read.value?.kind === "none" &&
    !(shown.kind === "problem" && shown.again === "retry")
  )
    found.push("drops a lost answer")
  return found
}

function explore(view: View, until?: string) {
  const waiting = [
    start("none", false),
    start("none", true),
    start("none", false, false),
    start("elsewhere", true),
    start("here", true),
  ]
  const seen = new Set<string>()
  const found = new Set<string>()
  const shown = new Set<string>()
  for (const world of waiting) {
    const id = JSON.stringify(world, (key, value: unknown) =>
      key === "failed" && value !== undefined ? refusalOf(value).kind : value,
    )
    if (seen.has(id) || world.ended) continue
    seen.add(id)
    shown.add(viewOf(world, view).kind)
    for (const fault of faults(world, view)) found.add(fault)
    if (until && found.has(until)) return { found, shown, states: seen.size }
    waiting.push(...next(world, view))
  }
  return { found, shown, states: seen.size }
}

describe("making the account key", () => {
  it("ACCOUNTKEY-011 every-order: ends with a key here, a way on, or a reason", () => {
    const { found, shown, states } = explore(makingView)
    expect([...found]).toEqual([])
    expect([...shown].sort()).toEqual(
      ["make_code", "open_here", "problem", "ready", "send", "tell", "working"].sort(),
    )
    expect(states).toBeGreaterThan(500)
  })

  const sent = (session: MakingSession): MakingSession => ({ ...session, sent: false })
  const forgets = (session: MakingSession): MakingSession => ({
    ...session,
    code: session.code === "made" ? "unasked" : session.code,
  })
  it.each<[string, View]>([
    [
      "sends unasked",
      (heard, change, session, where) => makingView(heard, change, sent(session), where),
    ],
    [
      "makes a key without a word",
      (heard, change, session, where) => {
        const shown = makingView(heard, change, session, where)
        return shown.kind === "tell" ? { kind: "send" } : shown
      },
    ],
    [
      "asks for a second code",
      (heard, change, session, where) =>
        makingView(heard, change, forgets(session), where),
    ],
    [
      "takes the code away",
      (heard, change, session, where) =>
        heard.refusal
          ? { kind: "problem", refusal: heard.refusal, again: "read" }
          : makingView(heard, change, session, where),
    ],
    [
      "makes a code in the wrong vault",
      (heard, change, session, where) =>
        makingView(heard, change, session, { ...where, vaultHere: true }),
    ],
    [
      "says it failed before it was tried",
      (heard, change, session, where) =>
        makingView(heard, change, session, { ...where, opening: false }),
    ],
    [
      "drops a lost answer",
      (heard, change, session, where) =>
        makingView(
          heard,
          change.kind === "unsure" ? { kind: "none" } : change,
          session,
          where,
        ),
    ],
    [
      "ready without a key",
      (heard, change, session, where) =>
        change.kind === "refused" && change.refusal.kind === "changed_since"
          ? { kind: "ready" }
          : makingView(heard, change, session, where),
    ],
  ])("ACCOUNTKEY-011 is-caught: a step that %s", (fault, view) => {
    expect([...explore(view, fault).found]).toContain(fault)
  })
})

describe("an offer that was taken back", () => {
  it("ACCOUNTKEY-021 chosen: asks again and never sends the old yes as only you", () => {
    const change = { kind: "create", nessaHelps: true } as const
    const refusal = { kind: "changed_since" } as const
    const where = { opening: false, vaultHere: true }
    const session = { ...newMaking, nessaHelps: true, told: true, sent: true }
    const heard = { value: { kind: "none" }, refusal: undefined } as const
    for (const held of [
      { kind: "none" } as const,
      { kind: "refused", id: "1", change, refusal } as const,
    ])
      expect(makingView(heard, held, session, where)).toEqual({
        kind: "tell",
        offersHelp: false,
      })
  })
})
