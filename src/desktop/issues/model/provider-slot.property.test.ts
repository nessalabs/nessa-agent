/**
 * ProviderSlotView.tla's steps, in random order, against `stepSlot`: the
 * gateway answers each read at any later step with what is true then, answers
 * arrive in any order, and the version and the fence move between every
 * step. After each step the model's rules must hold of what is painted.
 */
import { describe, expect, it } from "vitest"
import {
  closedSlot,
  paintedOf,
  stepSlot,
  waitingOn,
  type SlotAnswer,
  type SlotMachine,
  type SlotTold,
} from "./provider-slot"

function mulberry32(seed: number) {
  let a = seed
  return () => {
    a = (a + 0x6d2b79f5) | 0
    let t = Math.imul(a ^ (a >>> 15), 1 | a)
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296
  }
}

/** The provider offers no page at this version, as the model's NoPageAt. */
const noPageAt = (version: number) => version % 3 === 2

interface World {
  version: number
  fence: number
  told: SlotTold
  slot: SlotMachine<string>
  reads: number[]
  answers: { request: number; answer: SlotAnswer<string> }[]
}

function check(world: World, trace: readonly string[]) {
  const painted = paintedOf(world.slot.view)
  if (!painted) return
  const why = trace.join(" ")
  const fence = world.slot.view.state === "closed" ? 0 : world.slot.view.fence
  // PaintedIsTold, of a settled slot; one asking again keeps the older paint
  // it had, behind the same fence.
  if (world.slot.view.state !== "loading")
    expect(painted.version, why).toBeGreaterThanOrEqual(world.told.version)
  expect(fence, why).toBe(world.told.fence)
  // PaintedMatchesOffer
  expect(painted.state === "plain", why).toBe(noPageAt(painted.version))
  if (painted.state === "shown") expect(painted.page, why).toBe(`page@${painted.version}`)
  // PaintedWasReal
  expect(painted.version, why).toBeLessThanOrEqual(world.version)
  expect(fence, why).toBeLessThanOrEqual(world.fence)
}

function run(seed: number, steps: number) {
  const random = mulberry32(seed)
  const pick = <T>(items: readonly T[]): T => items[Math.floor(random() * items.length)]!
  const world: World = {
    version: 1,
    fence: 1,
    told: { version: 1, fence: 1 },
    slot: closedSlot,
    reads: [],
    answers: [],
  }
  const trace: string[] = []
  const step = (event: Parameters<typeof stepSlot<string>>[1]) => {
    const before = waitingOn(world.slot.view)
    world.slot = stepSlot(world.slot, event)
    const after = waitingOn(world.slot.view)
    if (after !== undefined && after !== before) world.reads.push(after)
  }
  for (let i = 0; i < steps; i += 1) {
    const moves: (() => void)[] = [
      () => step({ kind: "open", told: world.told }),
      () => step({ kind: "close" }),
      () => {
        world.version += 1
      },
      () => {
        world.fence += 1
      },
      () => {
        world.told = { version: world.version, fence: world.fence }
        step({ kind: "told", told: world.told })
      },
    ]
    if (world.reads.length > 0)
      moves.push(() => {
        const request = world.reads.splice(Math.floor(random() * world.reads.length), 1)[0]!
        world.answers.push({
          request,
          answer: {
            issueVersion: world.version,
            sourceVersion: world.fence,
            ...(noPageAt(world.version) ? {} : { page: `page@${world.version}` }),
          },
        })
      })
    if (world.answers.length > 0)
      moves.push(() => {
        const { request, answer } = world.answers.splice(
          Math.floor(random() * world.answers.length),
          1,
        )[0]!
        step(random() < 0.1 ? { kind: "failed", request } : { kind: "answer", request, answer })
      })
    const move = pick(moves)
    trace.push(String(moves.indexOf(move)))
    move()
    check(world, trace)
  }
}

describe("ProviderSlotView's steps against the reducer", () => {
  it("holds every rule over many random orders", () => {
    for (let seed = 1; seed <= 400; seed += 1) run(seed, 120)
  })

  it("paints only the newest request's answer", () => {
    let slot = stepSlot(closedSlot as SlotMachine<string>, {
      kind: "open",
      told: { version: 1, fence: 1 },
    })
    slot = stepSlot(slot, { kind: "told", told: { version: 3, fence: 1 } })
    const old = stepSlot(slot, {
      kind: "answer",
      request: 1,
      answer: { issueVersion: 1, sourceVersion: 1, page: "old" },
    })
    expect(old.view.state).toBe("loading")
    const newest = stepSlot(slot, {
      kind: "answer",
      request: 2,
      answer: { issueVersion: 3, sourceVersion: 1, page: "new" },
    })
    expect(paintedOf(newest.view)).toEqual({ state: "shown", version: 3, page: "new" })
  })

  it("keeps the page painted while a newer version loads", () => {
    let slot = stepSlot(closedSlot as SlotMachine<string>, {
      kind: "open",
      told: { version: 1, fence: 1 },
    })
    slot = stepSlot(slot, {
      kind: "answer",
      request: 1,
      answer: { issueVersion: 1, sourceVersion: 1, page: "one" },
    })
    slot = stepSlot(slot, { kind: "told", told: { version: 2, fence: 1 } })
    expect(waitingOn(slot.view)).toBe(2)
    expect(paintedOf(slot.view)).toEqual({ state: "shown", version: 1, page: "one" })
  })

  it("drops an answer from a fence it was not told of, and closes when told", () => {
    let slot = stepSlot(closedSlot as SlotMachine<string>, {
      kind: "open",
      told: { version: 1, fence: 1 },
    })
    slot = stepSlot(slot, {
      kind: "answer",
      request: 1,
      answer: { issueVersion: 1, sourceVersion: 2, page: "other" },
    })
    expect(slot.view.state).toBe("loading")
    slot = stepSlot(slot, { kind: "told", told: { version: 1, fence: 2 } })
    expect(slot.view.state).toBe("closed")
  })
})
