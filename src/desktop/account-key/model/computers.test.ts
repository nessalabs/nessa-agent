import { describe, expect, it } from "vitest"
import type { AccountKeyChange, CloudRefusal, KeyDevice } from "../../cloud"
import {
  heldReducer,
  nothingHeld,
  type Held,
  type HeldEvent,
} from "../../cloud/model/held"
import { CloudRefused, mayHaveHappened, refusalOf } from "../../cloud/model/refusal"
import { computersView, type Computer, type ComputersView } from "./computers"

type View = typeof computersView
type HeldComputers = Held<readonly KeyDevice[], AccountKeyChange>
type Id = "here" | "mini" | "old"

interface World {
  readonly held: HeldComputers
  readonly removing: Id | undefined
  readonly holds: readonly Id[]
  readonly before: readonly Id[] | undefined
  readonly keyHere: boolean
  readonly applied: string | undefined
  readonly reading: boolean
  readonly sends: number
  readonly retries: number
}

const lost: CloudRefusal = { kind: "unanswered" }
const device = (deviceId: Id): Computer => ({
  deviceId,
  name: deviceId,
  label: deviceId,
  kind: "computer",
  here: deviceId === "here",
  opens: deviceId !== "old",
  signedIn: true,
})
const start: World = {
  held: heldReducer(nothingHeld<readonly KeyDevice[], AccountKeyChange>(), {
    type: "ask",
  }),
  removing: undefined,
  holds: ["mini", "here", "old"],
  before: undefined,
  keyHere: true,
  applied: undefined,
  reading: true,
  sends: 0,
  retries: 0,
}

function shownIn({ held, removing }: World, view: View): ComputersView {
  const { value, failed } = held.read
  return view(
    { value, refusal: failed === undefined ? undefined : refusalOf(failed) },
    held.change,
    removing && device(removing),
  )
}

const hears = (
  world: World,
  ...events: HeldEvent<readonly KeyDevice[], AccountKeyChange>[]
): World => ({ ...world, held: events.reduce(heldReducer, world.held) })
const reads = (world: World): World => ({
  ...hears(world, { type: "ask" }),
  reading: true,
})
const without = (world: World, id: Id): World => ({
  ...world,
  before: world.holds,
  holds: world.holds.filter((each) => each !== id),
})

function gatewayAnswers(world: World): readonly World[] {
  const { change } = world.held
  if (
    change.kind !== "sending" ||
    (change.change.kind !== "remove_device" && change.change.kind !== "sign_out_device")
  )
    return []
  const withCode = change.change.kind === "remove_device"
  const { id } = change
  const target = change.change.deviceId as Id
  const refuse = (to: World, refusal: CloudRefusal) =>
    reads(hears(to, { type: "refuse", id, refusal }))
  const done = (to: World) => reads(hears(to, { type: "done", id }))
  if (world.applied === id) return [done(world), refuse(world, lost)]
  const applied = { ...without(world, target), applied: id }
  return [
    refuse(world, lost),
    ...(withCode ? [refuse(world, { kind: "wrong_code" })] : []),
    ...(world.holds.includes(target)
      ? [done(applied), refuse(applied, lost)]
      : [withCode ? refuse(world, { kind: "gone" }) : done(world)]),
  ]
}

function presses(world: World, shown: ComputersView): readonly World[] {
  if (shown.kind === "list") {
    if (world.removing)
      return [{ ...hears(world, { type: "dismiss" }), removing: undefined }]
    return shown.computers
      .filter(({ here }) => !here)
      .map(({ deviceId }) => ({
        ...hears(world, { type: "dismiss" }),
        removing: deviceId as Id,
      }))
  }
  if (shown.kind !== "remove" || shown.busy) return []
  if (shown.again !== undefined) {
    if (world.retries > 1) return []
    const pressed = { ...world, retries: world.retries + 1 }
    return [shown.again === "read" ? reads(pressed) : hears(pressed, { type: "retry" })]
  }
  const back = { ...hears(world, { type: "dismiss" }), removing: undefined }
  if (world.sends > 2) return [back]
  const deviceId = shown.computer.deviceId as Id
  return [
    back,
    {
      ...hears(
        world,
        ...(world.held.change.kind === "unsure" ? [{ type: "dismiss" } as const] : []),
        {
          type: "send",
          id: `${world.sends + 1}`,
          change: shown.computer.opens
            ? { kind: "remove_device", deviceId, code: "code" }
            : { kind: "sign_out_device", deviceId },
        },
      ),
      sends: world.sends + 1,
    },
  ]
}

function next(world: World, view: View): readonly World[] {
  const all = [...gatewayAnswers(world), ...presses(world, shownIn(world, view))]
  const { read } = world.held
  const heard = JSON.stringify(read.value?.map(({ deviceId }) => deviceId))
  if (world.reading) {
    const seq = read.asked
    const fails = (refusal: CloudRefusal) => ({
      ...hears(world, { type: "fail", seq, error: new CloudRefused(refusal) }),
      reading: false,
    })
    all.push(fails(world.keyHere ? lost : { kind: "changed_since" }))
    if (world.keyHere)
      for (const ids of [world.holds, ...(world.before ? [world.before] : [])])
        all.push({
          ...hears(world, { type: "answer", seq, value: ids.map(device) }),
          reading: false,
        })
  } else if (heard !== JSON.stringify(world.holds) || !world.keyHere) {
    all.push(reads(world))
  }
  if (world.holds.includes("old")) all.push(without(world, "old"))
  if (world.keyHere) all.push({ ...world, keyHere: false })
  return all
}

function faults(world: World, view: View): readonly string[] {
  const { read, change } = world.held
  const shown = shownIn(world, view)
  const found: string[] = []
  const refusal = read.failed === undefined ? undefined : refusalOf(read.failed).kind
  const listed = read.value?.some(({ deviceId }) => deviceId === world.removing)
  if (shown.kind === "remove" && shown.computer.deviceId !== world.removing)
    found.push("asks about another computer")
  if (
    shown.kind === "list" &&
    world.removing &&
    (listed || ["sending", "confirming"].includes(change.kind))
  )
    found.push("says it is removed too early")
  if ((shown.kind === "closed") !== (refusal === "changed_since"))
    found.push("stays without the key")
  const waits = shown.kind === "reading" || (shown.kind === "remove" && shown.busy)
  if (waits && !world.reading && change.kind !== "sending")
    found.push("waits for nothing")
  if (shown.kind === "remove" && listed) {
    if (
      change.kind === "unsure" &&
      mayHaveHappened(change.refusal) &&
      shown.again !== "change"
    )
      found.push("drops a lost answer")
    if (
      (change.kind === "refused" || change.kind === "unsure") &&
      shown.alert === undefined
    )
      found.push("says nothing about a refusal")
  }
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

function explore(view: View, until?: string) {
  const waiting = [start]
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

describe("the person's computers", () => {
  it("ACCOUNTKEY-016 same-name: tells two computers with one name apart", () => {
    const twins = ["user-a1b2", "user-c3d4"].map((deviceId) => ({
      ...device("mini"),
      deviceId,
      name: "Mac mini",
    }))
    const shown = computersView(
      { value: [device("here"), ...twins], refusal: undefined },
      { kind: "none" },
      undefined,
    )
    expect(shown.kind === "list" && shown.computers.map(({ label }) => label)).toEqual([
      "here",
      "Mac mini (a1b2)",
      "Mac mini (c3d4)",
    ])
  })

  it("ACCOUNTKEY-016 another-computer: an answer about one says nothing about another", () => {
    const change = {
      kind: "remove_device",
      deviceId: "old",
      code: "code",
    } as const
    const about = (id: Id) =>
      computersView(
        { value: [device("mini"), device("old")], refusal: undefined },
        { kind: "unsure", id: "1", change, refusal: lost },
        device(id),
      )
    expect(about("old")).toMatchObject({ again: "change" })
    expect(about("mini")).toMatchObject({ alert: undefined, again: undefined })
  })

  it("ACCOUNTKEY-016 removed-elsewhere: says so when somebody was faster", () => {
    const change = { kind: "remove_device", deviceId: "old", code: "code" } as const
    expect(
      computersView(
        { value: [device("old")], refusal: undefined },
        { kind: "refused", id: "1", change, refusal: { kind: "gone" } },
        device("old"),
      ),
    ).toMatchObject({ alert: "old was already removed.", busy: false })
  })

  it("ACCOUNTKEY-018 still-signed-in: goes on to signing out a device that only lost the key", () => {
    const change = { kind: "remove_device", deviceId: "mini", code: "code" } as const
    const left = { ...device("mini"), opens: false }
    expect(
      computersView(
        { value: [device("here"), left], refusal: undefined },
        { kind: "none" },
        device("mini"),
      ),
    ).toMatchObject({
      kind: "remove",
      busy: false,
      step: "sign_out_too",
      computer: { opens: false },
    })
    const { opens: _, ...untold } = left
    expect(
      computersView(
        { value: [untold], refusal: undefined },
        { kind: "none" },
        device("mini"),
      ),
      "nothing says that it lost the key",
    ).toMatchObject({ kind: "remove", step: "sign_out" })
    expect(
      computersView(
        { value: [device("here"), left], refusal: undefined },
        { kind: "confirming", id: "1", change },
        device("mini"),
      ),
    ).toMatchObject({ kind: "remove", busy: true })
  })

  it("ACCOUNTKEY-016 every-order: removes only the computer on the screen, and says so only when it is gone", () => {
    const { found, shown, states } = explore(computersView)
    expect(found).toEqual([])
    expect(shown).toEqual(["closed", "list", "reading", "remove", "unread"])
    expect(states).toBeGreaterThan(1_000)
  })

  it.each<[string, View]>([
    [
      "asks about another computer",
      (heard, change, removing) => {
        const shown = computersView(heard, change, removing)
        const first = heard.value?.[0] && device("mini")
        return shown.kind === "remove" && first ? { ...shown, computer: first } : shown
      },
    ],
    [
      "says it is removed too early",
      (heard, change, removing) =>
        computersView(heard, change, change.kind === "confirming" ? undefined : removing),
    ],
    [
      "stays without the key",
      (heard, change, removing) =>
        computersView({ ...heard, refusal: undefined }, change, removing),
    ],
    [
      "waits for nothing",
      (heard, change, removing) =>
        computersView(
          heard.refusal?.kind === "unanswered" ? { ...heard, refusal: undefined } : heard,
          change,
          removing,
        ),
    ],
    [
      "drops a lost answer",
      (heard, change, removing) =>
        computersView(
          heard,
          change.kind === "unsure" ? { kind: "none" } : change,
          removing,
        ),
    ],
  ])("ACCOUNTKEY-016 is-caught: a list that %s", (fault, view) => {
    expect(explore(view, fault).found).toContain(fault)
  })
})
