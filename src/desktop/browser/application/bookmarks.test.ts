import { describe, expect, it, vi } from "vitest"
import type { BookmarkPicture } from "../model/bookmark-changes"
import { expected, type Bookmarks, type BookmarkStep } from "../model/bookmarks"
import { withoutBookmarks } from "../model/window-bookmarks"
import {
  createBookmarks,
  type BookmarkAnswer,
  type BookmarkAsk,
  type BookmarkFollower,
} from "./bookmarks"

const settled = () => new Promise<void>((done) => setTimeout(done))

function gateway({ stored }: { stored?: string } = {}) {
  let follower: BookmarkFollower | undefined
  let kept: BookmarkPicture = { revision: 0, items: [] }
  let told = true
  let held: string | null = stored ?? null
  const asks: BookmarkAsk[] = []
  const answers: (BookmarkAnswer | "lost")[] = []
  const notKept: (string | null)[] = []
  let ids = 0
  const tell = (picture = kept) => follower?.told(picture)
  const done = new Map<string, number>()
  const store = createBookmarks({
    port: {
      follow(next) {
        follower = next
      },
      async change(ask) {
        asks.push(ask)
        const next = answers.shift()
        if (next && next !== "lost") return next
        const moved = ask.ifRevision !== undefined && ask.ifRevision !== kept.revision
        if (moved) return { kind: "refused", code: "revision_moved" }
        const before = done.get(ask.requestId)
        if (before !== undefined) return { kind: "changed", revision: before }
        kept = {
          revision: kept.revision + 1,
          items: expected(kept.items, ask.steps),
        }
        done.set(ask.requestId, kept.revision)
        if (told) tell()
        return next === "lost"
          ? { kind: "unknown" }
          : { kind: "changed", revision: kept.revision }
      },
    },
    limits: { steps: 3, foldersDeep: 8, bytes: 10_000, name: 200, address: 2_048 },
    newId: () => `n${ids++}`,
    after: (_ms, run) => {
      const timer = setTimeout(run)
      return () => clearTimeout(timer)
    },
    retryMs: 0,
    notKept: (code) => notKept.push(code),
    ...(stored === undefined
      ? {}
      : {
          fromWindow: {
            read: () => held,
            forget: (urls: readonly string[]) => (held = withoutBookmarks(held, urls)),
          },
        }),
  })
  const listener = vi.fn()
  store.subscribe(listener)
  return {
    store,
    asks,
    answers,
    notKept,
    tell,
    holdPictures: () => (told = false),
    unread: () => follower?.unread(),
    elsewhere(steps: readonly BookmarkStep[]) {
      kept = { revision: kept.revision + 1, items: expected(kept.items, steps) }
    },
    kept: () => kept,
    held: () => held,
  }
}

const names = (items: Bookmarks) => items.map((each) => each.name)

describe("a change shows at once and is kept by the gateway", () => {
  it("[BOOKMARKPAGE-005|test|nothing-saved-before-it-was-read] saves nothing before the bookmarks are read", async () => {
    const { store, asks, tell } = gateway()
    expect(store.view().status).toBe("reading")
    expect(store.save("https://one.test", "One")).toEqual({ kind: "notRead" })
    tell()
    expect(store.view().status).toBe("ready")
    expect(store.save("https://one.test", "One").kind).toBe("added")
    expect(names(store.view().items)).toEqual(["One"])
    expect(store.save("https://ONE.test/", "Again")).toMatchObject({
      kind: "held",
      bookmark: { name: "One" },
    })
    await settled()
    expect(asks).toHaveLength(1)
  })

  it("[BOOKMARKPAGE-005|test|shown-once-until-it-is-kept] keeps a change shown until the picture that has it, and never twice", async () => {
    const at = gateway()
    at.tell()
    at.holdPictures()
    at.store.save("https://one.test", "One")
    at.store.save("https://two.test", "Two")
    await settled()
    expect(at.kept().revision).toBe(2)
    expect(names(at.store.view().items)).toEqual(["One", "Two"])
    at.elsewhere([{ kind: "delete", id: at.kept().items[0].id }])
    at.tell()
    expect(names(at.store.view().items)).toEqual(["Two"])
  })

  it("[BOOKMARKPAGE-005|test|sent-in-order] sends changes one after the other, in order", async () => {
    const at = gateway()
    at.tell()
    const saved = at.store.save("https://one.test", "One")
    if (saved.kind !== "added") throw new Error(saved.kind)
    const { id } = saved.bookmark
    at.store.change([{ kind: "rename", id, name: "Uno" }])
    at.store.change([{ kind: "delete", id }])
    await settled()
    expect(at.asks.map((ask) => ask.steps[0].kind)).toEqual(["add", "rename", "delete"])
    expect(at.kept()).toEqual({ revision: 3, items: [] })
  })

  it("[BOOKMARKPAGE-005|test|a-refused-change-is-taken-back] takes a refused change back and says why, and keeps the others", async () => {
    const at = gateway()
    at.tell()
    at.answers.push({ kind: "refused", code: "bookmarks_full" })
    at.store.save("https://one.test", "One")
    at.store.save("https://two.test", "Two")
    await settled()
    expect(names(at.store.view().items)).toEqual(["Two"])
    expect(at.notKept).toEqual(["bookmarks_full"])
  })

  it("[BOOKMARKPAGE-005|test|a-lost-answer] asks again under the same name when the answer was lost, and gives up in the end", async () => {
    const at = gateway()
    at.tell()
    at.answers.push("lost")
    at.store.save("https://one.test", "One")
    for (let turn = 0; turn < 4; turn++) await settled()
    expect(new Set(at.asks.map((ask) => ask.requestId)).size).toBe(1)
    expect(at.asks).toHaveLength(2)
    expect(at.kept().revision).toBe(1)
    at.answers.push(...Array.from({ length: 4 }, () => ({ kind: "unknown" }) as const))
    at.store.save("https://two.test", "Two")
    for (let turn = 0; turn < 8; turn++) await settled()
    expect(at.asks).toHaveLength(6)
    expect(at.notKept).toEqual([null])
    expect(names(at.store.view().items)).toEqual(["One"])
  })

  it("[BOOKMARKPAGE-005|test|kept-under-another-id] a change to one another window kept first reaches that one", async () => {
    const at = gateway()
    at.tell()
    at.holdPictures()
    const id = "n0"
    at.answers.push({ kind: "changed", revision: 1, held: new Map([[id, "there"]]) })
    const saved = at.store.save("https://a.test/", "A")
    expect(saved).toMatchObject({ kind: "added", bookmark: { id } })
    at.store.change([{ kind: "rename", id, name: "Mine" }])
    await settled()
    expect(at.asks[1].steps).toEqual([{ kind: "rename", id: "there", name: "Mine" }])
    expect(at.store.known(id)).toBe("there")
  })

  it("[BOOKMARKPAGE-005|test|removed-and-saved-again] a page saved again is not the one that was removed", async () => {
    const at = gateway()
    at.elsewhere([
      {
        kind: "add",
        id: "z",
        name: "Z",
        url: "https://a.test/",
        folder: null,
        before: null,
      },
    ])
    at.tell()
    at.holdPictures()
    at.store.change([{ kind: "delete", id: "z" }])
    const saved = at.store.save("https://a.test/", "A")
    if (saved.kind !== "added") throw new Error(saved.kind)
    const { id } = saved.bookmark
    expect(at.store.known(id)).toBe(id)
    at.store.change([{ kind: "rename", id, name: "Mine" }])
    for (let turn = 0; turn < 3; turn++) await settled()
    at.tell()
    expect(names(at.store.view().items)).toEqual(["Mine"])
    expect(at.notKept).toEqual([])
  })

  it("[BOOKMARKPAGE-005|test|cannot-be-read] says when they can’t be read, and shows what it knew", () => {
    const at = gateway()
    at.tell()
    at.store.save("https://one.test", "One")
    at.unread()
    expect(at.store.view().status).toBe("unread")
    expect(names(at.store.view().items)).toEqual(["One"])
    expect(at.store.save("https://two.test", "Two").kind).toBe("notRead")
  })
})

const old = (url: string, name: string, folder = "Bookmarks") => ({
  id: url,
  url,
  name,
  folder,
})

describe("bookmarks an earlier Nessa kept in the window", () => {
  const stored = JSON.stringify([
    old("https://a.test/", "A"),
    old("https://b.test", "B", "Reading"),
    old("javascript:alert(1)", "bad"),
    null,
    old("https://c.test/", "", "Reading"),
    old("https://d.test/", "D", "Tools"),
    old("https://A.test", "A again"),
  ])

  it("[BOOKMARKPAGE-006|test|carried-over-once] are carried over once, in their folders, and then forgotten there", async () => {
    const at = gateway({ stored })
    at.tell()
    for (let turn = 0; turn < 4; turn++) await settled()
    const { items } = at.kept()
    const inside = (id: string | null) =>
      items.filter((each) => each.folder === id).map((each) => each.name)
    expect(inside(null)).toEqual(["A", "Reading", "Tools"])
    const reading = items.find((each) => each.name === "Reading")
    expect(inside(reading?.id ?? "")).toEqual(["B", "c.test"])
    expect(at.asks.every((ask) => ask.steps.length <= 3)).toBe(true)
    expect(at.held()).toBeNull()
    const before = at.asks.length
    at.tell()
    await settled()
    expect(at.asks).toHaveLength(before)
  })

  it("[BOOKMARKPAGE-006|test|the-list-moved-meanwhile] wait for the newest picture when the bookmarks moved", async () => {
    const at = gateway({ stored })
    const before = at.kept()
    at.elsewhere([
      { kind: "add", id: "r", name: "Reading", url: null, folder: null, before: null },
    ])
    at.tell(before)
    await settled()
    expect(at.kept().revision).toBe(1)
    expect(at.notKept).toEqual([])
    at.tell()
    for (let turn = 0; turn < 4; turn++) await settled()
    expect(at.kept().items.filter((each) => each.name === "Reading")).toHaveLength(1)
    expect(at.held()).toBeNull()
  })

  it("[BOOKMARKPAGE-006|test|an-address-written-another-way] are asked for once, however the gateway writes them", async () => {
    const at = gateway({ stored: JSON.stringify([old("https://a.test/", "A")]) })
    at.answers.push({ kind: "changed", revision: 0, held: new Map([["n0", "there"]]) })
    at.tell()
    for (let turn = 0; turn < 4; turn++) await settled()
    at.tell()
    await settled()
    expect(at.asks).toHaveLength(1)
    expect(at.held()).toBeNull()
  })

  it("[BOOKMARKPAGE-006|test|one-the-gateway-cannot-keep] lose only the one that can’t be kept", async () => {
    const at = gateway({ stored })
    const bad = { kind: "refused", code: "invalid_request" } as const
    at.answers.push(bad, bad)
    at.tell()
    for (let turn = 0; turn < 8; turn++) await settled()
    expect(names(at.kept().items)).toEqual([
      "Reading",
      "B",
      "c.test",
      "Tools",
      "D",
      "A again",
    ])
    expect(at.notKept).toEqual(["invalid_request"])
    expect(at.held()).toBeNull()
  })

  it("[BOOKMARKPAGE-006|test|not-again-after-a-stop] what was carried over is not carried again", async () => {
    const at = gateway({ stored })
    at.answers.push({ kind: "changed", revision: 0 })
    at.answers.push({ kind: "refused", code: "bookmarks_full" })
    at.tell()
    for (let turn = 0; turn < 4; turn++) await settled()
    expect(at.asks).toHaveLength(2)
    expect(at.held()).not.toContain("a.test")
    expect(at.held()).toContain("d.test")
  })

  it("[BOOKMARKPAGE-006|test|made-though-no-answer-came] forgets what the gateway turns out to have", async () => {
    const at = gateway({ stored })
    at.answers.push("lost", { kind: "unknown" }, { kind: "unknown" }, { kind: "unknown" })
    at.tell()
    for (let turn = 0; turn < 8; turn++) await settled()
    expect(at.asks).toHaveLength(4)
    expect(at.held()).not.toContain("https://a.test/")
    expect(at.held()).toContain("d.test")
  })

  it("[BOOKMARKPAGE-006|test|refused-and-kept-in-the-window] stay in the window when the gateway refuses them", async () => {
    const at = gateway({ stored })
    at.answers.push({ kind: "refused", code: "bookmarks_full" })
    at.tell()
    await settled()
    at.tell()
    await settled()
    expect(at.asks).toHaveLength(1)
    expect(at.held()).toBe(stored)
    expect(at.notKept).toEqual(["bookmarks_full"])
  })
})
