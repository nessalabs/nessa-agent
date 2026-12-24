import { describe, expect, it } from "vitest"
import { everything } from "./library-ask"
import {
  noFeed,
  refusedGateways,
  rowsDrawn,
  staleCursor,
  stepLibraryFeed,
  stillAdding,
  toFetch,
  type LibraryFeed,
  type LibraryFeedEvent,
} from "./library-feed"
import type { LibraryWireRow } from "./library-row"

function targets(ids: readonly string[]) {
  return ids.map((gatewayId) => ({
    gatewayId,
    ask: { sort: "newest" as const, limit: 1 },
  }))
}

function row(id: string, recordedAt: number): LibraryWireRow {
  return {
    conversationId: `c-${id}`,
    artifactId: id,
    name: `${id}.md`,
    mediaType: "text/markdown",
    kind: "document",
    size: 1,
    version: 1,
    digest: `d-${id}`,
    recordedAtMs: recordedAt,
    revision: 1,
    publisher: "agent",
    reach: "own",
  }
}

function run(events: readonly LibraryFeedEvent[]): LibraryFeed {
  return events.reduce(stepLibraryFeed, noFeed)
}

const asked: LibraryFeedEvent = {
  type: "asked",
  question: everything,
  gateways: targets(["a", "b"]),
  keep: false,
}

describe("a refresh of a list that was scrolled", () => {
  const kept: LibraryFeedEvent = { ...asked, gateways: targets(["a"]), keep: true }
  const page = (at: number, asks: number, last: number): LibraryFeedEvent => ({
    type: "answered",
    asked: asks,
    gatewayId: "a",
    page: {
      rows: [row(`r${at}`, 100 - at)],
      ...(at < last ? { next: { incarnation: "i", seq: at } } : {}),
      whole: true,
    },
  })
  const read = (at: number, asks: number, last: number): LibraryFeedEvent[] => [
    { type: "fetching", asked: asks, gatewayId: "a" },
    page(at, asks, last),
  ]
  const scrolled = [
    { ...asked, gateways: targets(["a"]) },
    ...read(1, 1, 4),
    { type: "wantMore", rows: 1 } as const,
    ...read(2, 1, 4),
    { type: "wantMore", rows: 1 } as const,
    ...read(3, 1, 4),
  ]
  const drawnIds = (feed: LibraryFeed) => rowsDrawn(feed).map((each) => each.artifactId)

  it("[LIBRARY-022|test|a-refresh-keeps-its-length] keeps every row on screen until as many are read again", () => {
    expect(drawnIds(run(scrolled))).toEqual(["r1", "r2", "r3"])
    let events = [...scrolled, kept]
    for (const at of [1, 2, 3]) {
      const before = run(events)
      expect(before.held).not.toBeNull()
      expect(drawnIds(before)).toEqual(["r1", "r2", "r3"])
      expect(toFetch(before)).toHaveLength(1)
      events = [...events, ...read(at, 2, 4)]
    }
    expect(run(events).held).toBeNull()
    expect(drawnIds(run(events))).toEqual(["r1", "r2", "r3"])
  })

  it("[LIBRARY-022|test|a-refresh-keeps-its-length] shows a list that became shorter once there is no more", () => {
    const feed = run([...scrolled, kept, ...read(1, 2, 2), ...read(2, 2, 2)])
    expect(feed.held).toBeNull()
    expect(drawnIds(feed)).toEqual(["r1", "r2"])
  })

  it("[LIBRARY-022|test|a-refresh-keeps-its-length] keeps the rows when the gateway's pages changed halfway", () => {
    const feed = run([
      ...scrolled,
      kept,
      ...read(1, 2, 4),
      { type: "fetching", asked: 2, gatewayId: "a" },
      { type: "refused", asked: 2, gatewayId: "a", refusal: "stale-cursor" },
      kept,
    ])
    expect(drawnIds(feed)).toEqual(["r1", "r2", "r3"])
  })

  it("[LIBRARY-022|test|a-refresh-keeps-its-length] reads on when the end is reached during the refresh", () => {
    const feed = run([
      ...scrolled,
      kept,
      { type: "wantMore", rows: 1 },
      ...read(1, 2, 4),
      ...read(2, 2, 4),
      ...read(3, 2, 4),
    ])
    expect(feed.held).toBeNull()
    expect(toFetch(feed)).toHaveLength(1)
  })
})

describe("the Library feed's refusals", () => {
  it("[LIBRARY-024|test|a-refusing-computer-is-named] shows the other computer's rows and names the one that refused", () => {
    const feed = run([
      asked,
      { type: "fetching", asked: 1, gatewayId: "a" },
      { type: "fetching", asked: 1, gatewayId: "b" },
      { type: "refused", asked: 1, gatewayId: "a", refusal: "not_allowed" },
      {
        type: "answered",
        asked: 1,
        gatewayId: "b",
        page: { rows: [row("b1", 5)], whole: true },
      },
    ])
    expect(rowsDrawn(feed).map((each) => each.artifactId)).toEqual(["b1"])
    expect(refusedGateways(feed).map((each) => each.gatewayId)).toEqual(["a"])
    expect(toFetch(feed)).toEqual([])
  })

  it("[LIBRARY-024|test|a-stale-cursor-starts-again] asks for page one again", () => {
    const feed = run([
      { ...asked, gateways: targets(["a"]) },
      { type: "fetching", asked: 1, gatewayId: "a" },
      {
        type: "answered",
        asked: 1,
        gatewayId: "a",
        page: { rows: [row("a1", 5)], next: { incarnation: "i", seq: 4 }, whole: true },
      },
      { type: "wantMore", rows: 60 },
      { type: "fetching", asked: 1, gatewayId: "a" },
      { type: "refused", asked: 1, gatewayId: "a", refusal: "stale-cursor" },
    ])
    expect(staleCursor(feed)).toBe(true)
    expect(refusedGateways(feed)).toEqual([])
  })

  it("[LIBRARY-024|test|chats-that-could-not-be-checked] says so while a computer's listing is not whole", () => {
    const feed = run([
      { ...asked, gateways: targets(["a"]) },
      { type: "fetching", asked: 1, gatewayId: "a" },
      { type: "answered", asked: 1, gatewayId: "a", page: { rows: [], whole: false } },
    ])
    expect(stillAdding(feed)).toBe(true)
  })

  it("pages on next even when a page holds fewer rows than asked", () => {
    const feed = run([
      { ...asked, gateways: targets(["a"]) },
      { type: "fetching", asked: 1, gatewayId: "a" },
      {
        type: "answered",
        asked: 1,
        gatewayId: "a",
        page: { rows: [row("a1", 5)], next: { incarnation: "i", seq: 1 }, whole: true },
      },
      { type: "wantMore", rows: 60 },
    ])
    expect(toFetch(feed).map((each) => each.gatewayId)).toEqual(["a"])
  })
})

describe("asking a new question", () => {
  it("[LIBRARY-022|test|a-new-question-asks-page-one-only] forgets how far the last question was read", () => {
    const scrolled = run([
      { ...asked, gateways: targets(["a"]) },
      { type: "wantMore", rows: 300 },
    ])
    const fresh = stepLibraryFeed(scrolled, {
      type: "asked",
      question: { ...everything, query: "plan" },
      gateways: targets(["a"]),
      keep: false,
    })
    const answered = [
      { type: "fetching", asked: 2, gatewayId: "a" },
      {
        type: "answered",
        asked: 2,
        gatewayId: "a",
        page: { rows: [row("p1", 5)], next: { incarnation: "i", seq: 1 }, whole: true },
      },
    ] as const satisfies readonly LibraryFeedEvent[]
    expect(toFetch(answered.reduce(stepLibraryFeed, fresh))).toEqual([])
  })

  it("never asks a computer the project is not on", () => {
    const feed = run([
      { ...asked, gateways: [{ gatewayId: "a", ask: null }, ...targets(["b"])] },
    ])
    expect(toFetch(feed).map((each) => each.gatewayId)).toEqual(["b"])
  })
})

describe("the kinds the Type menu offers", () => {
  const answer = (
    gatewayId: string,
    kinds: LibraryFeed["kinds"] | undefined,
    asked = 1,
  ): LibraryFeedEvent => ({
    type: "answered",
    asked,
    gatewayId,
    page: { rows: [], whole: true, ...(kinds ? { kinds } : {}) },
  })
  const fetching = (gatewayId: string, asked = 1): LibraryFeedEvent => ({
    type: "fetching",
    asked,
    gatewayId,
  })

  it("[LIBRARY-026|test|the-menu-offers-the-union-once-every-computer-answered] offers nothing until every computer's first page, then the union in catalog order", () => {
    const half = run([
      asked,
      fetching("a"),
      fetching("b"),
      answer("a", ["image", "document"]),
    ])
    expect(half.kinds).toEqual([])
    const both = stepLibraryFeed(half, answer("b", ["page", "image"]))
    expect(both.kinds).toEqual(["document", "page", "image"])
  })

  it("[LIBRARY-026|test|a-computer-that-does-not-know-offers-every-kind] offers every kind when one computer answers without kinds, and nothing for one that refused", () => {
    const unknown = run([
      asked,
      fetching("a"),
      fetching("b"),
      answer("a", ["image"]),
      answer("b", undefined),
    ])
    expect(unknown.kinds).toBeNull()
    const refused = run([
      asked,
      fetching("a"),
      fetching("b"),
      answer("a", ["image"]),
      { type: "refused", asked: 1, gatewayId: "b", refusal: "not_allowed" },
    ])
    expect(refused.kinds).toEqual(["image"])
  })

  it("[LIBRARY-026|test|a-new-question-keeps-the-last-kinds-until-answered] keeps the last question's kinds until every computer answers the new one, and drops a late answer", () => {
    const first = run([
      asked,
      fetching("a"),
      fetching("b"),
      answer("a", ["image"]),
      answer("b", ["code"]),
    ])
    const again = stepLibraryFeed(first, {
      ...asked,
      question: { ...everything, type: "image" },
    })
    expect(again.kinds).toEqual(["image", "code"])
    const late = stepLibraryFeed(
      stepLibraryFeed(again, fetching("a", 2)),
      answer("a", ["pdf"], 1),
    )
    expect(late.kinds).toEqual(["image", "code"])
    const answered = [
      fetching("b", 2),
      answer("a", ["pdf"], 2),
      answer("b", [], 2),
    ].reduce(stepLibraryFeed, late)
    expect(answered.kinds).toEqual(["pdf"])
  })

  it("[LIBRARY-026|test|only-a-first-page-names-kinds] keeps a computer's first-page kinds when its later pages say nothing", () => {
    const paged = run([
      asked,
      fetching("a"),
      fetching("b"),
      {
        type: "answered",
        asked: 1,
        gatewayId: "a",
        page: {
          rows: [row("x", 9)],
          next: { incarnation: "i", seq: 1 },
          whole: true,
          kinds: ["document", "video"],
        },
      },
      answer("b", []),
      { type: "wantMore", rows: 5 },
      fetching("a"),
      answer("a", undefined),
    ])
    expect(paged.kinds).toEqual(["document", "video"])
  })

  const named = (
    gatewayId: string,
    apps: LibraryFeed["apps"] | undefined,
    asked = 1,
  ): LibraryFeedEvent => ({
    type: "answered",
    asked,
    gatewayId,
    page: { rows: [], whole: true, ...(apps ? { apps } : {}) },
  })

  it("[PLUGIN-010|test|library-app-menu-offers-apps-that-exist] offers the apps every computer named once all answered, none for one that refused, and nothing known when one did not say", () => {
    const half = run([asked, fetching("a"), fetching("b"), named("a", ["notes"])])
    expect(half.apps).toEqual([])
    const both = stepLibraryFeed(half, named("b", ["student-workspace", "notes"]))
    expect(both.apps).toEqual(["notes", "student-workspace"])
    const refused = run([
      asked,
      fetching("a"),
      fetching("b"),
      named("a", ["notes"]),
      { type: "refused", asked: 1, gatewayId: "b", refusal: "not_allowed" },
    ])
    expect(refused.apps).toEqual(["notes"])
    const unknown = run([
      asked,
      fetching("a"),
      fetching("b"),
      named("a", ["notes"]),
      named("b", undefined),
    ])
    expect(unknown.apps).toBeNull()
    const again = stepLibraryFeed(both, {
      ...asked,
      question: { ...everything, app: "notes" },
    })
    expect(again.apps).toEqual(["notes", "student-workspace"])
  })
})
