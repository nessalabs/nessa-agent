import { expect, it } from "vitest"
import { selectionPlace } from "./selection-place"

const box = { top: 40, left: 10, width: 400, height: 600 }
const pill = { roomAbove: 56, halfWidth: 60 }
const words = (top: number, bottom: number, left: number, width: number) => ({
  top,
  bottom,
  left,
  width,
})

it("[QUOTE-004|test|pill-stays-in-view] sits above the words, or below near the top", () => {
  expect(selectionPlace(words(300, 320, 150, 100), box, 25, pill)).toEqual({
    left: 190,
    top: 285,
    below: false,
    lean: 0,
  })
  expect(selectionPlace(words(50, 70, 150, 100), box, 0, pill)).toMatchObject({
    top: 30,
    below: true,
  })
})

it("[QUOTE-004|test|pill-stays-in-view] stays in view over words longer than the view", () => {
  const place = selectionPlace(words(-200, 900, 150, 100), box, 500, pill)
  expect(place).toMatchObject({ below: true, top: 500 + 600 - 56 })
})

it("[QUOTE-004|test|pill-stays-in-view] keeps inside the sides and points at the words", () => {
  expect(selectionPlace(words(300, 320, 20, 30), box, 0, pill)).toMatchObject({
    left: 60,
    lean: -35,
  })
  expect(selectionPlace(words(300, 320, 400, 10), box, 0, pill)).toMatchObject({
    left: 340,
    lean: 40,
  })
})
