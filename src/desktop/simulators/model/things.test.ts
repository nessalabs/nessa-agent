import { expect, it } from "vitest"
import {
  nameOf,
  pointable,
  pointedAt,
  pointedNext,
  pointedStill,
  wordsOf,
  type Thing,
} from "./things"

const thing = (
  role: string,
  label: string,
  [x, y, width, height]: readonly [number, number, number, number],
): Thing => ({ role, label, x, y, width, height })

const app = thing("application", "Low Tide", [0, 0, 10_000, 10_000])
const list = thing("table", "Places", [500, 2_000, 9_000, 6_000])
const row = thing("button", "Tides", [500, 4_500, 9_000, 1_000])
const empty = thing("button", "Hidden", [500, 4_600, 0, 0])
const things = pointable([app, list, row, empty])

it("[SIMVIEW-023|test|smallest] means the smallest thing there, never the whole screen or one that isn't seen", () => {
  expect(things).toEqual([list, row])
  expect(pointedAt(things, { x: 5_000, y: 5_000 }).thing).toBe(row)
  expect(pointedAt(things, { x: 5_000, y: 3_000 }).thing).toBe(list)
  expect(pointedAt(things, { x: 5_000, y: 9_000 })).toEqual({
    at: { x: 5_000, y: 9_000 },
  })
})

it("[SIMVIEW-023|test|by-keys] goes through the things one by one, and around", () => {
  const first = pointedNext(things, undefined, 1)
  expect(first?.thing).toBe(list)
  const second = pointedNext(things, first, 1)
  expect(second?.thing).toBe(row)
  expect(pointedNext(things, second, 1)?.thing).toBe(list)
  expect(pointedNext(things, undefined, -1)?.thing).toBe(row)
  expect(pointedNext([], undefined, 1)).toBeUndefined()
})

it("[SIMVIEW-023|test|read-again] keeps what is pointed at when the screen is read again, else what is there now", () => {
  const onList = pointedNext(things, undefined, 1)
  if (!onList) throw new Error("nothing to point at")
  const again = things.map((each) => ({ ...each }))
  expect(pointedStill(again, onList).thing).toBe(again[0])
  expect(pointedStill([row], onList)).toEqual({ at: { x: 5_000, y: 5_000 }, thing: row })
})

it("[SIMVIEW-023|test|words] says what it is, what it holds and where", () => {
  const field: Thing = {
    ...thing("AXSearchField", "Find a\nplace", [0, 1_000, 4_000, 500]),
    value: "tides",
  }
  expect(wordsOf({ at: { x: 1, y: 1_001 }, thing: field }, "iPhone 17")).toBe(
    [
      "“Find a place” search field on the iPhone 17 simulator",
      "It holds “tides”",
      "At x 2000, y 1250, in ten-thousandths of the screen",
    ].join("\n"),
  )
  expect(wordsOf({ at: { x: 10, y: 20 } }, "iPhone 17")).toBe(
    "A place on the iPhone 17 simulator\nAt x 10, y 20, in ten-thousandths of the screen",
  )
  expect(nameOf({ at: { x: 0, y: 0 } })).toBe("This place")
  const long = thing("", "a".repeat(300), [0, 0, 10, 10])
  expect(nameOf({ at: { x: 0, y: 0 }, thing: long })).toBe(`“${"a".repeat(199)}…” item`)
})
