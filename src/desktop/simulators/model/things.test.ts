import { expect, it } from "vitest"
import {
  nameOf,
  pointable,
  pointedAt,
  pointedNext,
  pointedStill,
  wordsOf,
  type Pointed,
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
const things = pointable({ items: [app, list, row, empty], complete: true })
const cutShort = { ...things, complete: false }

const place = (x: number, y: number): Pointed => ({
  at: { x, y },
  from: "place",
  complete: true,
})

it("[SIMVIEW-023|test|smallest] means the smallest thing there, never the whole screen or one that isn't seen", () => {
  expect(things.items).toEqual([list, row])
  expect(pointedAt(things, { x: 5_000, y: 5_000 }).thing).toBe(row)
  expect(pointedAt(things, { x: 5_000, y: 3_000 }).thing).toBe(list)
  expect(pointedAt(things, { x: 5_000, y: 9_000 })).toEqual({
    at: { x: 5_000, y: 9_000 },
    from: "place",
    complete: true,
  })
})

it("[SIMVIEW-023|test|by-keys] goes through the things one by one, and around", () => {
  const first = pointedNext(things, undefined, 1)
  expect(first?.thing).toBe(list)
  const second = pointedNext(things, first, 1)
  expect(second?.thing).toBe(row)
  expect(pointedNext(things, second, 1)?.thing).toBe(list)
  expect(pointedNext(things, undefined, -1)?.thing).toBe(row)
  expect(pointedNext({ items: [], complete: true }, undefined, 1)).toBeUndefined()
})

it("[SIMVIEW-023|test|read-again] keeps what is pointed at when the screen is read again, else what is there now", () => {
  const onList = pointedNext(things, undefined, 1)
  if (!onList) throw new Error("nothing to point at")
  const again = { items: things.items.map((each) => ({ ...each })), complete: true }
  expect(pointedStill(again, onList).thing).toBe(again.items[0])
  expect(pointedStill({ items: [row], complete: true }, onList).thing).toBe(row)
  const onPlace = pointedAt({ items: [list], complete: false }, { x: 5_000, y: 5_000 })
  expect(pointedStill(things, onPlace)).toEqual({
    at: { x: 5_000, y: 5_000 },
    thing: row,
    from: "place",
    complete: true,
  })
})

it("[SIMVIEW-023|test|words] says what it is, what it holds and where", () => {
  const field: Thing = {
    ...thing("AXSearchField", "Find a\nplace", [0, 1_000, 4_000, 500]),
    value: "tides",
  }
  expect(wordsOf({ ...place(1, 1_001), thing: field }, "iPhone 17")).toBe(
    [
      "“Find a place” search field on the iPhone 17 simulator",
      "It holds “tides”",
      "At x 2000, y 1250, in ten-thousandths of the screen",
    ].join("\n"),
  )
  expect(wordsOf(place(10, 20), "iPhone 17")).toBe(
    "A place on the iPhone 17 simulator\nAt x 10, y 20, in ten-thousandths of the screen",
  )
  expect(nameOf(place(0, 0))).toBe("This place")
  const long = thing("", "a".repeat(300), [0, 0, 10, 10])
  expect(nameOf({ ...place(0, 0), thing: long })).toBe(`“${"a".repeat(199)}…” item`)
})

it("[SIMVIEW-023|test|cut-short] doubts a thing found by its place in a list that isn't whole, not one that was chosen", () => {
  const found = pointedAt(cutShort, { x: 700, y: 2_100 })
  expect(nameOf(found)).toBe("“Places” table, or something in it")
  expect(wordsOf(found, "iPhone 17")).toBe(
    "“Places” table, or something in it, on the iPhone 17 simulator\nAt x 700, y 2100, in ten-thousandths of the screen",
  )
  const chosen = pointedNext(cutShort, undefined, 1)
  expect(chosen && nameOf(chosen)).toBe("“Places” table")
})
