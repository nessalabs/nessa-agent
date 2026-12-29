import { describe, expect, it } from "vitest"
import type { CloudDevice, DeviceSignOut, CloudRefusal } from "../../cloud"
import {
  heldReducer,
  nothingHeld,
  type Held,
  type HeldEvent,
} from "../../cloud/model/held"
import { CloudRefused, refusalOf } from "../../cloud/model/refusal"
import { devicesView, named, type DevicesView, type NamedDevice } from "./devices-view"

type HeldDevices = Held<readonly CloudDevice[], DeviceSignOut>
type Event = HeldEvent<readonly CloudDevice[], DeviceSignOut>

const device = (deviceId: string): NamedDevice => ({
  deviceId,
  name: deviceId,
  label: deviceId,
  kind: "computer",
  here: deviceId === "here",
  signedInAt: 1,
})

interface World {
  readonly held: HeldDevices
  readonly leaving: string | undefined
  readonly holds: readonly string[]
  readonly applied: readonly string[]
  readonly pressed: readonly string[]
  readonly ids: number
  readonly answers: number
}

const lost: CloudRefusal = { kind: "unanswered" }
const refused: CloudRefusal = { kind: "not_your_account" }
const start: World = {
  held: heldReducer(nothingHeld<readonly CloudDevice[], DeviceSignOut>(), {
    type: "ask",
  }),
  leaving: undefined,
  holds: ["phone", "here", "mini"],
  applied: [],
  pressed: [],
  ids: 0,
  answers: 0,
}

const hears = (world: World, ...events: Event[]): World => ({
  ...world,
  held: events.reduce(heldReducer, world.held),
})

function shown({ held, leaving }: World): DevicesView {
  const { value, failed } = held.read
  return devicesView(
    { value, refusal: failed === undefined ? undefined : refusalOf(failed) },
    held.change,
    leaving === undefined ? undefined : device(leaving),
  )
}

function next(world: World): readonly World[] {
  const { held } = world
  const steps: World[] = []
  const seq = held.read.asked
  const reads = (to: World) => hears(to, { type: "ask" })
  if (world.answers < 4) {
    const answered = { ...world, answers: world.answers + 1 }
    steps.push(
      hears(answered, { type: "answer", seq, value: world.holds.map(device) }),
      hears(answered, { type: "fail", seq, error: new CloudRefused(lost) }),
    )
  }
  if (held.change.kind === "sending") {
    const { id } = held.change
    const { deviceId } = held.change.change
    const applied: World = {
      ...world,
      holds: world.holds.filter((each) => each !== deviceId),
      applied: [...world.applied, deviceId],
    }
    steps.push(
      reads(hears(applied, { type: "done", id })),
      reads(hears(applied, { type: "refuse", id, refusal: lost })),
      reads(hears(world, { type: "refuse", id, refusal: lost })),
      reads(hears(world, { type: "refuse", id, refusal: refused })),
    )
  }
  const view = shown(world)
  if (view.kind === "list") {
    if (world.leaving !== undefined)
      return [{ ...hears(world, { type: "dismiss" }), leaving: undefined }]
    for (const { deviceId, here } of view.devices)
      if (!here) steps.push({ ...hears(world, { type: "dismiss" }), leaving: deviceId })
  }
  if (view.kind === "sign_out" && !view.busy && world.ids < 2) {
    if (view.again === "change")
      steps.push({ ...hears(world, { type: "retry" }), ids: world.ids + 1 })
    if (view.again === "read") steps.push(reads(world))
    if (view.again === undefined) {
      const { deviceId } = view.device
      const id = `press-${world.ids + 1}`
      steps.push(
        {
          ...hears(world, { type: "send", id, change: { kind: "sign_out", deviceId } }),
          ids: world.ids + 1,
          pressed: [...world.pressed, deviceId],
        },
        { ...hears(world, { type: "dismiss" }), leaving: undefined },
      )
    }
  }
  return steps
}

function everyWorld(): readonly World[] {
  const seen = new Map<string, World>()
  const waiting = [start]
  for (let world = waiting.pop(); world; world = waiting.pop()) {
    if (seen.size > 20000) throw new Error("grows without end")
    const key = keyOf(world)
    if (seen.has(key)) continue
    seen.set(key, world)
    waiting.push(...next(world))
  }
  return [...seen.values()]
}

function keyOf(world: World): string {
  const { asked, from, shown: heard, value } = world.held.read
  return JSON.stringify([
    { ...world, held: world.held.change },
    value?.map((each) => each.deviceId),
    refusedAs(world),
    from > asked,
    Math.min(asked - heard, 1),
  ])
}

function refusedAs({ held }: World): string | undefined {
  const { failed } = held.read
  return failed === undefined ? undefined : refusalOf(failed).kind
}

describe("the devices of an account", () => {
  const worlds = everyWorld()

  it("[NDEV-084|test|every-order] signs out only what was pressed, and says so until it knows", () => {
    expect(worlds.length).toBeGreaterThan(200)
    const kinds = new Set<string>()
    for (const world of worlds) {
      const view = shown(world)
      kinds.add(view.kind)
      for (const each of world.applied) expect(world.pressed).toContain(each)
      const { change } = world.held
      if (change.kind === "none") continue
      if (view.kind === "sign_out") {
        expect(view.device.deviceId).toBe(change.change.deviceId)
        expect(view.busy).toBe(
          change.kind === "sending" ||
            (change.kind === "confirming" && world.held.read.failed === undefined),
        )
        if (change.kind === "unsure") {
          expect(view.again).toBe("change")
          expect(view.alert).toBeDefined()
        }
      }
    }
    expect([...kinds].sort()).toEqual(["list", "reading", "sign_out", "unread"])
  })

  it("[NDEV-084|test|never-stuck] always has a next step", () => {
    for (const world of worlds) {
      const view = shown(world)
      if (view.kind === "reading") expect(world.held.read.failed).toBeUndefined()
      if (view.kind === "sign_out" && view.alert && !view.again)
        expect(world.held.change.kind).toBe("refused")
    }
  })

  it("[NDEV-084|test|same-names] tells devices of the same name apart, and this one comes first", () => {
    const mac = (deviceId: string) => ({ ...device(deviceId), name: "MacBook" })
    expect(named([mac("aaaa1111"), mac("bbbb2222")]).map((each) => each.label)).toEqual([
      "MacBook (1111)",
      "MacBook (2222)",
    ])
    const view = shown({
      ...start,
      held: heldReducer(start.held, {
        type: "answer",
        seq: start.held.read.asked,
        value: ["phone", "here"].map(device),
      }),
    })
    expect(view.kind === "list" && view.devices.map((each) => each.deviceId)).toEqual([
      "here",
      "phone",
    ])
  })
})
