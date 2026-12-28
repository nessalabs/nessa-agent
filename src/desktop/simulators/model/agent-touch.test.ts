import { expect, it } from "vitest"
import {
  type Arrow,
  arrowAfter,
  arrowBefore,
  arrowMs,
  touchOf,
  type AgentUse,
} from "./agent-touch"

const use = (number: number, tool: string, sent: Record<string, number>): AgentUse => ({
  number,
  tool,
  sent: Object.entries(sent).map(([name, value]) => ({ name, value })),
})
const tap = (number: number, x = 5000, y = 2500) => use(number, "tap", { x, y })
const across = { fromX: 1, fromY: 2, toX: 3, toY: 4 }
const passes = (arrow: Arrow) => arrowAfter(arrow, { type: "passed", by: arrow })

it("[SIMVIEW-012|test|tap] comes in at the first place, goes to the next, and rests there", () => {
  const first = arrowAfter(arrowBefore(undefined), { type: "used", use: tap(1) })
  expect(first).toMatchObject({
    is: "going",
    at: { x: 5000, y: 2500 },
    takesMs: arrowMs.comes,
  })
  const resting = passes(first)
  expect(resting).toMatchObject({ is: "resting", at: { x: 5000, y: 2500 } })
  expect(arrowAfter(resting, { type: "passed", by: first })).toBe(resting)
  const next = arrowAfter(resting, { type: "used", use: tap(2, 10, 20) })
  expect(next).toMatchObject({ is: "going", at: { x: 10, y: 20 }, takesMs: arrowMs.goes })
  expect(arrowAfter(next, { type: "used", use: tap(2, 10, 20) })).toBe(next)
})

it("[SIMVIEW-012|test|drag] goes to where a drag starts, then along it for as long as it took", () => {
  const drag = use(1, "drag", { ...across, milliseconds: 900 })
  const going = arrowAfter(arrowBefore(undefined), { type: "used", use: drag })
  expect(going).toMatchObject({ is: "going", at: { x: 1, y: 2 } })
  const dragging = passes(going)
  expect(dragging).toMatchObject({ is: "dragging", at: { x: 3, y: 4 }, takesMs: 900 })
  expect(passes(dragging)).toMatchObject({
    is: "resting",
    at: { x: 3, y: 4 },
  })
  expect(touchOf(use(1, "drag", across))?.milliseconds).toBe(300)
  expect(touchOf(use(1, "drag", { ...across, milliseconds: 60_000 }))?.milliseconds).toBe(
    5_000,
  )
})

it("[SIMVIEW-012|test|leaves] is away once it rested", () => {
  const used = { type: "used", use: tap(4) } as const
  const resting = passes(arrowAfter(arrowBefore(undefined), used))
  expect(resting).toMatchObject({ takesMs: 6_000 })
  expect(passes(resting)).toEqual({ is: "away", seen: 4 })
})

it("[SIMVIEW-012|test|not-the-past] leaves out what was done before", () => {
  const before = arrowBefore(tap(7))
  expect(arrowAfter(before, { type: "used", use: tap(7) })).toBe(before)
  expect(arrowAfter(before, { type: "used", use: undefined })).toBe(before)
  expect(arrowAfter(before, { type: "used", use: tap(8) }).is).toBe("going")
})

it.each([
  use(1, "look", {}),
  use(1, "press", {}),
  use(1, "tap-item", {}),
  use(1, "tap", { x: 1 }),
  use(1, "tap", { x: 1, y: 10_001 }),
  use(1, "drag", { fromX: 1, fromY: 2 }),
])("[SIMVIEW-012|test|other-tools] $tool with $sent has no place", (one) => {
  expect(touchOf(one)).toBeUndefined()
  const after = arrowAfter(arrowBefore(undefined), { type: "used", use: one })
  expect(after).toEqual({ is: "away", seen: 1 })
})
