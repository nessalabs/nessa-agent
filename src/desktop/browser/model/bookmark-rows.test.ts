import { describe, expect, it } from "vitest"
import { bookmarkRows, dropAt, foundBookmarks, heldCounts } from "./bookmark-rows"
import { expected, isWithin, samePlace, type Bookmarks } from "./bookmarks"

const folder = (id: string, within: string | null = null) => ({
  id,
  name: id.toUpperCase(),
  url: null,
  folder: within,
})
const page = (id: string, within: string | null = null) => ({
  id,
  name: id.toUpperCase(),
  url: `https://${id}.test/`,
  folder: within,
})

const marks: Bookmarks = [
  page("a"),
  folder("f"),
  page("b", "f"),
  folder("g", "f"),
  page("c", "g"),
  folder("e"),
  page("d"),
]

const drop = (id: string, row: number, down: number, level = 0, closed: string[] = []) =>
  dropAt(bookmarkRows(marks, new Set(closed)), marks, id, { row, down, level }, 8)

describe("the rows", () => {
  it("[BOOKMARKPAGE-003|test|open-folders-are-shown] shows what is in open folders, a step further in", () => {
    const rows = (closed: string[]) =>
      bookmarkRows(marks, new Set(closed)).map((row) => `${row.level}${row.item.id}`)
    expect(rows([])).toEqual(["0a", "0f", "1b", "1g", "2c", "0e", "0d"])
    expect(rows(["g"])).toEqual(["0a", "0f", "1b", "1g", "0e", "0d"])
    expect(rows(["f"])).toEqual(["0a", "0f", "0e", "0d"])
    expect(Object.fromEntries(heldCounts(marks))).toEqual({ f: 2, g: 1 })
  })

  it("[BOOKMARKPAGE-003|test|found-by-every-word] finds by every word in the name or the address", () => {
    expect(foundBookmarks(marks, " B ").map((each) => each.id)).toEqual(["b"])
    expect(foundBookmarks(marks, "https a").map((each) => each.id)).toEqual(["a"])
    expect(foundBookmarks(marks, "nothing here")).toEqual([])
  })
})

describe("where a carried row lands", () => {
  it("[BOOKMARKPAGE-004|test|into-and-beside-a-folder] goes into a folder at its middle, and beside it at its edges", () => {
    expect(drop("d", 1, 0.5)).toMatchObject({ folder: "f", before: null })
    expect(drop("d", 1, 0.1)).toMatchObject({ folder: null, before: "f" })
    expect(drop("d", 1, 0.9)).toMatchObject({ folder: "f", before: "b" })
    expect(drop("d", 1, 0.9, 0, ["f"])).toMatchObject({ folder: null, before: "e" })
  })

  it("[BOOKMARKPAGE-004|test|out-of-a-folder-to-the-side] leaves a folder at its end as far as it is carried to the side", () => {
    expect(drop("a", 4, 0.9, 5)).toMatchObject({ folder: "g", before: null })
    expect(drop("a", 4, 0.9, 1)).toMatchObject({ folder: "f", before: null })
    expect(drop("a", 4, 0.9, 0)).toMatchObject({ folder: null, before: "e" })
    expect(drop("c", 4, 0.9, 0)).toMatchObject({ folder: null, before: "e" })
  })

  it("[BOOKMARKPAGE-004|test|from-every-point] lands somewhere it can be, or nowhere, from every point", () => {
    for (const closed of [[], ["f"], ["g"], ["f", "g", "e"]])
      for (const { id } of marks)
        for (let row = 0; row <= marks.length + 1; row++)
          for (const down of [0, 0.3, 0.5, 0.7, 0.99])
            for (const level of [-3, 0, 1, 2, 9]) {
              const place = drop(id, row, down, level, closed)
              if (!place) continue
              expect(isWithin(marks, place.folder, id)).toBe(false)
              expect(samePlace(marks, id, place)).toBe(false)
              const moved = expected(marks, [{ kind: "move", id, ...place }])
              expect(moved).toHaveLength(marks.length)
              expect(moved.map((each) => each.id)).not.toBe(marks.map((each) => each.id))
              expect(samePlace(moved, id, place)).toBe(true)
            }
  })

  it("[BOOKMARKPAGE-004|test|no-deeper-than-folders-go] is no place for a folder that would go too deep", () => {
    const deep: Bookmarks = [
      folder("one"),
      folder("two", "one"),
      folder("three", "two"),
      folder("tall"),
      folder("in", "tall"),
      page("a"),
    ]
    const rows = bookmarkRows(deep, new Set())
    const at = (id: string, row: number, most: number) =>
      dropAt(rows, deep, id, { row, down: 0.5, level: 0 }, most)?.folder
    expect(at("tall", 0, 3)).toBe("one")
    expect(at("tall", 1, 3)).toBeUndefined()
    expect(at("tall", 1, 4)).toBe("two")
    expect(at("in", 2, 3)).toBeUndefined()
    expect(at("a", 2, 3)).toBe("three")
  })

  it("[BOOKMARKPAGE-004|test|below-the-last-row] lands in an empty list and below the last row", () => {
    expect(drop("a", 99, 0)).toMatchObject({ folder: null, before: null })
  })
})
