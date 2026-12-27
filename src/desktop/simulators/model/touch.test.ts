import { expect, it } from "vitest"
import { inputOfTouch } from "./touch"

const limits = { dragMs: 5_000 }

const box = { left: 100, top: 50, width: 200, height: 400 }
const down = { x: 150, y: 150, at: 1_000 }

it("[SIMVIEW-007|test|tap] a short press is a tap at its place in the picture", () => {
  expect(inputOfTouch(box, down, { x: 153, y: 151, at: 1_120 }, limits)).toEqual({
    kind: "tap",
    at: { x: 2_500, y: 2_500 },
  })
})

it("[SIMVIEW-007|test|drag] a press that moves is a drag of its length and time, held inside the picture", () => {
  expect(inputOfTouch(box, down, { x: 150, y: 900, at: 1_240 }, limits)).toEqual({
    kind: "drag",
    from: { x: 2_500, y: 2_500 },
    to: { x: 2_500, y: 10_000 },
    milliseconds: 240,
  })
})

it("[SIMVIEW-007|test|long-press] a long press is held in place, five seconds at most", () => {
  const spot = { x: 2_500, y: 2_500 }
  const held = { kind: "drag", from: spot, to: spot }
  expect(inputOfTouch(box, down, { ...down, at: 1_450 }, limits)).toEqual({
    ...held,
    milliseconds: 450,
  })
  expect(inputOfTouch(box, down, { ...down, at: 99_000 }, limits)).toEqual({
    ...held,
    milliseconds: 5_000,
  })
})
