import { expect, it } from "vitest"
import { spotIn, touchAfter, touchDown } from "./touch"

const box = { left: 100, top: 50, width: 200, height: 400 }

it("[SIMVIEW-007|test|spot] finds the finger's place in the picture and holds it inside", () => {
  expect(spotIn(box, { x: 150, y: 150 })).toEqual({ x: 2_500, y: 2_500 })
  expect(spotIn(box, { x: 20, y: 900 })).toEqual({ x: 0, y: 10_000 })
})

it("[SIMVIEW-007|test|follows] tells one finger's touch in numbered steps, from down to lifted", () => {
  const down = touchDown("one", { x: 1, y: 2 })
  expect(down).toMatchObject({ touchId: "one", step: 0, isLifted: false })
  const moved = touchAfter(down, { x: 3, y: 4 })
  expect(moved).toMatchObject({ step: 1, at: { x: 3, y: 4 }, isLifted: false })
  expect(touchAfter(moved, { x: 5, y: 6 }, true)).toEqual({
    kind: "touch",
    touchId: "one",
    step: 2,
    at: { x: 5, y: 6 },
    isLifted: true,
  })
})
