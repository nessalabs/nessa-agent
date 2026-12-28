import { expect, it } from "vitest"
import {
  type Arrow,
  arrowAfter,
  arrowBefore,
  arrowMs,
  touchOf,
  type AgentUse,
} from "./agent-touch"

const asked = (number: number, tool: string, sent: Record<string, number>): AgentUse => ({
  number,
  tool,
  sent: Object.entries(sent).map(([name, value]) => ({ name, value })),
})
const tap = (number: number, x = 5000, y = 2500) => asked(number, "tap", { x, y })
const across = { fromX: 1, fromY: 2, toX: 3, toY: 4 }
const limits = { dragMs: 5_000 }
const passes = (arrow: Arrow) => arrowAfter(arrow, { type: "passed", by: arrow })

it("[SIMVIEW-012|test|tap] comes in at the first place, goes to the next, and rests there", () => {
  const first = arrowAfter(arrowBefore(undefined), { type: "used", limits, use: tap(1) })
  expect(first).toMatchObject({
    is: "going",
    at: { x: 5000, y: 2500 },
    takesMs: arrowMs.comes,
  })
  const resting = passes(first)
  expect(resting).toMatchObject({ is: "resting", at: { x: 5000, y: 2500 } })
  expect(arrowAfter(resting, { type: "passed", by: first })).toBe(resting)
  const next = arrowAfter(resting, { type: "used", limits, use: tap(2, 10, 20) })
  expect(next).toMatchObject({ is: "going", at: { x: 10, y: 20 }, takesMs: arrowMs.goes })
  expect(arrowAfter(next, { type: "used", limits, use: tap(2, 10, 20) })).toBe(next)
})

it("[SIMVIEW-012|test|tap-item] goes to a named thing once the phone said where it is, and once only", () => {
  const { sent: answered } = tap(1)
  const use = asked(2, "tap-item", {})
  const resting = passes(
    arrowAfter(arrowBefore(undefined), { type: "used", limits, use: tap(1) }),
  )
  const asking = arrowAfter(resting, { type: "used", limits, use })
  expect(asking).toBe(resting)
  const told = { type: "used", limits, use: { ...use, answered } } as const
  const going = arrowAfter(asking, told)
  expect(going).toMatchObject({ is: "going", seen: 2, at: { x: 5000, y: 2500 } })
  expect(arrowAfter(going, told)).toBe(going)
  expect(arrowAfter(arrowBefore(use), told).is).toBe("away")
})

it("[SIMVIEW-012|test|drag] goes to where a drag starts, then along it for as long as it took", () => {
  const drag = asked(1, "drag", { ...across, milliseconds: 900 })
  const going = arrowAfter(arrowBefore(undefined), { type: "used", limits, use: drag })
  expect(going).toMatchObject({ is: "going", at: { x: 1, y: 2 } })
  const dragging = passes(going)
  expect(dragging).toMatchObject({ is: "dragging", at: { x: 3, y: 4 }, takesMs: 900 })
  expect(passes(dragging)).toMatchObject({
    is: "resting",
    at: { x: 3, y: 4 },
  })
  expect(touchOf(asked(1, "drag", across), limits)?.milliseconds).toBe(300)
  expect(
    touchOf(asked(1, "drag", { ...across, milliseconds: 60_000 }), limits)?.milliseconds,
  ).toBe(5_000)
})

it("[SIMVIEW-012|test|leaves] is away once it rested", () => {
  const used = { type: "used", limits, use: tap(4) } as const
  const resting = passes(arrowAfter(arrowBefore(undefined), used))
  expect(resting).toMatchObject({ takesMs: 6_000 })
  const leaving = passes(resting)
  expect(leaving).toMatchObject({ is: "leaving", at: { x: 5000, y: 2500 } })
  expect(passes(leaving)).toEqual({ is: "away", seen: 4 })
})

it("[SIMVIEW-012|test|not-the-past] leaves out what was done before", () => {
  const before = arrowBefore(tap(7))
  expect(arrowAfter(before, { type: "used", limits, use: tap(7) })).toBe(before)
  expect(arrowAfter(before, { type: "used", limits, use: undefined })).toBe(before)
  expect(arrowAfter(before, { type: "used", limits, use: tap(8) }).is).toBe("going")
})

it.each([
  asked(1, "look", {}),
  asked(1, "press", {}),
  asked(1, "tap-item", { x: 5000, y: 2500 }),
  asked(1, "tap", { x: 1 }),
  asked(1, "tap", { x: 1, y: 10_001 }),
  asked(1, "drag", { fromX: 1, fromY: 2 }),
])("[SIMVIEW-012|test|other-tools] $tool with $sent has no place", (one) => {
  expect(touchOf(one, limits)).toBeUndefined()
  const after = arrowAfter(arrowBefore(undefined), { type: "used", limits, use: one })
  expect(after).toEqual({ is: "away", seen: 0 })
})

it.each(["going", "resting"])(
  "[SIMVIEW-012|test|other-tools] a look while %s leaves the touch and its time as they are",
  (is) => {
    const going = arrowAfter(arrowBefore(undefined), {
      type: "used",
      limits,
      use: tap(1),
    })
    const tapped = is === "going" ? going : passes(going)
    const looked = arrowAfter(tapped, { type: "used", limits, use: asked(2, "look", {}) })
    expect(looked).toBe(tapped)
  },
)
