import { expect, it } from "vitest"
import { iconsToKeep, readIcons, storedIcons } from "./bookmark-icons"

const items = [
  "https://a.test/1",
  "https://a.test/2",
  "https://b.test/",
  "https://c.test/",
].map((url, at) => ({
  id: `${at}`,
  name: url,
  url,
  folder: null,
}))

const room = { each: 40, all: 200 }

it("[BROWSERMARK-011|test|one-icon-for-each-site] keeps the newest icon of each bookmarked site", () => {
  const kept = new Map([
    ["https://a.test", "old"],
    ["https://b.test", "still"],
    ["https://gone.test", "gone"],
  ])
  const seen = (origin: string) => (origin === "https://a.test" ? "new" : null)
  expect([...iconsToKeep(items, seen, kept, room)]).toEqual([
    ["https://a.test", "new"],
    ["https://b.test", "still"],
  ])
})

it("[BROWSERMARK-011|test|only-so-much-room] leaves out what does not fit", () => {
  const seen = (origin: string) =>
    origin === "https://a.test" ? "x".repeat(41) : "y".repeat(30)
  const kept = iconsToKeep(items, seen, new Map(), { each: 40, all: 50 })
  expect([...kept.keys()]).toEqual(["https://b.test"])
})

it("[BROWSERMARK-011|test|read-back] reads back only pictures, and nothing from a broken entry", () => {
  const icons = new Map([["https://a.test", "data:image/png;base64,AA"]])
  expect(readIcons(storedIcons(icons))).toEqual(icons)
  expect(readIcons('{"https://a.test":"https://spy.test/a.png","b":1}').size).toBe(0)
  for (const broken of [null, "{", "null", "3"]) expect(readIcons(broken).size).toBe(0)
})
