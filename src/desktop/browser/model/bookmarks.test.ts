import { describe, expect, it } from "vitest"
import {
  bookmarkFolders,
  bookmarkFor,
  canBookmark,
  expected,
  filedSteps,
  isBookmark,
  isWithin,
  itemWithAll,
  neighbours,
  plainName,
  sameAddress,
  samePlace,
  type Bookmarks,
  type BookmarkStep,
} from "./bookmarks"

const ids = ["a", "b", "c", "d"]

const shape = (marks: Bookmarks) =>
  marks.map((each) => `${each.id}${isBookmark(each) ? "" : "/"}<${each.folder ?? ""}`)

function steps(marks: Bookmarks): readonly BookmarkStep[] {
  const places = [null, ...ids].flatMap((folder) =>
    [null, ...ids].map((before) => ({ folder, before })),
  )
  const [next] = ids.filter((id) => !marks.some((each) => each.id === id))
  return places.flatMap((place): readonly BookmarkStep[] => [
    ...ids.map((id) => ({ kind: "move", id, ...place }) as const),
    ...(next
      ? [
          { kind: "add", id: next, name: next, url: null, ...place } as const,
          {
            kind: "add",
            id: next,
            name: next,
            url: `https://${next}.test/`,
            ...place,
          } as const,
        ]
      : []),
  ])
}

function holds(met: boolean, rule: string, marks: Bookmarks, change: unknown) {
  if (!met) expect.fail(`${rule}: ${shape(marks).join()} after ${JSON.stringify(change)}`)
}

function whole(marks: Bookmarks) {
  expect(new Set(marks.map((each) => each.id)).size).toBe(marks.length)
  marks.forEach((each, at) => {
    if (each.folder === null) return
    const folder = marks.findIndex((other) => other.id === each.folder)
    expect(folder).toBeGreaterThanOrEqual(0)
    expect(folder).toBeLessThan(at)
    expect(isBookmark(marks[folder])).toBe(false)
    const block = itemWithAll(marks, each.folder)
    expect(marks.slice(folder, folder + block.length)).toEqual(block)
  })
}

describe("what the window expects of a change", () => {
  it("[BOOKMARKPAGE-002|test|every-list-of-up-to-four] keeps every folder before all it holds, in every list of up to four", () => {
    const seen = new Map<string, Bookmarks>([["", []]])
    const waiting: Bookmarks[] = [[]]
    for (let marks = waiting.pop(); marks; marks = waiting.pop()) {
      const from = shape(marks).join()
      for (const step of steps(marks)) {
        const next = expected(marks, [step])
        const key = shape(next).join()
        if (step.kind === "move") {
          holds(next.length === marks.length, "a move keeps every item", marks, step)
          if (next !== marks && samePlace(marks, step.id, step))
            holds(key === from, "a move to its own place changes nothing", marks, step)
        }
        if (seen.has(key)) continue
        whole(next)
        seen.set(key, next)
        waiting.push(next)
      }
    }
    expect(seen.size).toBeGreaterThan(1_000)
    for (const [from, marks] of seen)
      for (const { id } of marks) {
        const { up, down } = neighbours(marks, id)
        for (const [there, back] of [
          [up, "down"],
          [down, "up"],
        ] as const) {
          if (!there) continue
          const moved = expected(marks, [{ kind: "move", id, ...there }])
          holds(shape(moved).join() !== from, "a move changes the list", marks, there)
          const home = neighbours(moved, id)[back]
          if (!home) expect.fail(`no way back: ${from} after ${JSON.stringify(there)}`)
          const again = expected(moved, [{ kind: "move", id, ...home }])
          holds(shape(again).join() === from, "a move back undoes it", marks, there)
        }
        const without = expected(marks, [{ kind: "delete", id }])
        holds(
          without.length === marks.length - itemWithAll(marks, id).length &&
            !without.some((each) => isWithin(marks, each.id, id)),
          "a delete takes the item and all it holds",
          marks,
          id,
        )
      }
  })

  it("[BOOKMARKPAGE-002|test|a-step-that-cannot-be-made] changes nothing for a step that can’t be made", () => {
    const marks: Bookmarks = [
      { id: "f", name: "F", url: null, folder: null },
      { id: "p", name: "P", url: "https://p.test/", folder: "f" },
    ]
    const cannot: readonly BookmarkStep[] = [
      { kind: "move", id: "f", folder: "f", before: null },
      { kind: "move", id: "f", folder: "p", before: null },
      { kind: "move", id: "p", folder: null, before: "gone" },
      { kind: "add", id: "p", name: "x", url: null, folder: null, before: null },
      {
        kind: "add",
        id: "q",
        name: "x",
        url: "https://p.test/",
        folder: null,
        before: null,
      },
      { kind: "delete", id: "gone" },
      { kind: "rename", id: "gone", name: "x" },
    ]
    for (const step of cannot) expect(expected(marks, [step])).toEqual(marks)
  })
})

describe("[BROWSERMARK-001] one bookmark for each page", () => {
  it.each([
    "about:blank",
    "data:text/html,hi",
    "file:///etc/hosts",
    "nessa://chat",
    "https://me:secret@one.test/",
    `https://one.test/${"a".repeat(2_048)}`,
    "",
  ])("refuses %s", (url) => expect(canBookmark(url, 2_048)).toBe(false))

  it("finds a page however its address is written", () => {
    const marks: Bookmarks = [
      { id: "1", name: "One", url: "https://one.test/", folder: null },
    ]
    expect(bookmarkFor(marks, "https://ONE.test")?.id).toBe("1")
    expect(bookmarkFor(marks, "https://one.test/a")).toBeNull()
    expect(canBookmark(`https://one.test/${"a".repeat(2_031)}`, 2_048)).toBe(true)
  })

  it("knows an address its engine writes another way", () => {
    expect(sameAddress("https://a.test/x^y", "https://a.test/x%5Ey")).toBe(true)
    expect(sameAddress("https://a.test/x", "https://a.test/X")).toBe(false)
  })

  it("makes a name plain and cuts a long one between letters", () => {
    expect(plainName("  a\nb\t ", 200)).toBe("a b")
    expect(plainName("😀😀😀", 2)).toBe("😀😀")
    expect(plainName(" \n ", 200)).toBe("")
  })
})

describe("[BROWSERMARK-005] folders by their path", () => {
  it("names each by all it is in, and gives only its own bookmarks", () => {
    const marks: Bookmarks = [
      { id: "f", name: "F", url: null, folder: null },
      { id: "g", name: "G", url: null, folder: "f" },
      { id: "p", name: "P", url: "https://p.test/", folder: "g" },
      { id: "t", name: "T", url: "https://t.test/", folder: null },
    ]
    expect(
      bookmarkFolders(marks).map(({ path, bookmarks }) => [
        path,
        bookmarks.map((each) => each.id).join(),
      ]),
    ).toEqual([
      ["Bookmarks", "t"],
      ["F", ""],
      ["F / G", "p"],
    ])
    const own = { name: 200, newId: () => "n" }
    expect(filedSteps(marks, "t", { name: " ", newFolder: " " }, own)).toEqual([])
    expect(filedSteps(marks, "gone", { name: "x" }, own)).toEqual([])
    expect(filedSteps(marks, "t", { name: "T", newFolder: "F" }, own)).toEqual([
      { kind: "move", id: "t", folder: "f", before: null },
    ])
  })
})
