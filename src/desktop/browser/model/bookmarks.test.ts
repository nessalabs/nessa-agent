import { describe, expect, it } from "vitest"
import {
  bookmarkFolders,
  bookmarkFor,
  bookmarkLimits,
  changeBookmark,
  firstFolder,
  parseBookmarks,
  removeBookmark,
  saveBookmark,
  serializeBookmarks,
  type Bookmarks,
} from "./bookmarks"

const one = { id: "1", url: "https://one.test/", name: "One", folder: firstFolder }

function randomOf(seed: number) {
  let at = seed
  return (below: number) => {
    at = (at * 1_103_515_245 + 12_345) % 2_147_483_648
    return at % below
  }
}

describe("[BROWSERMARK-001] one bookmark for each page", () => {
  it("keeps identities and addresses single through random runs", () => {
    for (let seed = 1; seed <= 200; seed++) {
      const random = randomOf(seed)
      let marks: Bookmarks = []
      const owners = new Map<string, string>()
      for (let step = 0; step < 40; step++) {
        const id = `${seed}-${step}`
        const url = `https://site${random(6)}.test/`
        const some = marks[random(Math.max(marks.length, 1))]
        const move = random(4)
        if (move <= 1) {
          const held = bookmarkFor(marks, url)
          const saved = saveBookmark(marks, { id, url, title: random(2) ? "A page" : "" })
          if (held) expect(saved).toEqual({ kind: "held", bookmark: held })
          else {
            if (saved.kind !== "added") throw new Error(saved.kind)
            marks = saved.bookmarks
            owners.set(id, url)
          }
        } else if (some && move === 2)
          marks = changeBookmark(marks, some.id, {
            name: ["", "  ", "Named"][random(3)],
            folder: ["", "Reading", firstFolder][random(3)],
          })
        else if (some) marks = removeBookmark(marks, some.id)
        expect(new Set(marks.map((mark) => mark.id)).size).toBe(marks.length)
        expect(new Set(marks.map((mark) => mark.url)).size).toBe(marks.length)
        for (const mark of marks) {
          expect(owners.get(mark.id)).toBe(mark.url)
          expect(mark.name.trim()).not.toBe("")
          expect(mark.folder.trim()).not.toBe("")
        }
        expect(parseBookmarks(serializeBookmarks(marks))).toEqual(marks)
        expect(bookmarkFolders(marks).flatMap((folder) => folder.bookmarks).length).toBe(
          marks.length,
        )
      }
    }
  })

  it.each([
    "about:blank",
    "data:text/html,hi",
    "file:///etc/hosts",
    "nessa://chat",
    "https://me:secret@one.test/",
    `https://one.test/${"a".repeat(2_048)}`,
    "",
  ])("refuses %s", (url) => {
    expect(saveBookmark([], { id: "1", url, title: "x" })).toEqual({ kind: "notAPage" })
  })

  it("keeps an address at the limit", () => {
    const url = one.url + "a".repeat(bookmarkLimits.url - one.url.length)
    expect(saveBookmark([], { id: "1", url, title: "x" }).kind).toBe("added")
  })

  it("refuses the one past the limit and drops nothing", () => {
    const marks = Array.from({ length: bookmarkLimits.count }, (_, at) => ({
      ...one,
      id: `${at}`,
      url: `https://site.test/${at}`,
    }))
    const last = marks.slice(0, -1)
    expect(saveBookmark(last, { id: "x", url: one.url, title: null }).kind).toBe("added")
    expect(saveBookmark(marks, { id: "x", url: one.url, title: null })).toEqual({
      kind: "full",
    })
    expect(parseBookmarks(serializeBookmarks(marks))).toHaveLength(bookmarkLimits.count)
  })

  it("names a page with no title by its host and cuts a long one", () => {
    const named = (title: string | null) => {
      const saved = saveBookmark([], { id: "1", url: one.url, title })
      return saved.kind === "added" ? saved.bookmark.name : saved.kind
    }
    expect(named(null)).toBe("one.test")
    expect(named("   ")).toBe("one.test")
    expect(named("n".repeat(900))).toHaveLength(bookmarkLimits.name)
  })
})

describe("[BROWSERMARK-002] what storage holds", () => {
  it.each([null, undefined, 4, "", "{", "{}", "null", '"text"'])(
    "reads %j as none",
    (at) => expect(parseBookmarks(at)).toEqual([]),
  )

  it("leaves out what is not a bookmark and keeps the rest", () => {
    const two = { ...one, id: "2", url: "https://two.test/" }
    const stored = JSON.stringify([
      null,
      3,
      { ...one, url: "javascript:alert(1)" },
      { ...one, name: "" },
      { ...one, id: 7 },
      one,
      { ...two, id: "1" },
      { ...one, id: "9" },
      { ...two, extra: true },
    ])
    expect(parseBookmarks(stored)).toEqual([one, two])
  })
})
