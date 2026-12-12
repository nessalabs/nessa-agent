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
    mimeType: "text/markdown",
    kind: "document",
    size: 1,
    version: 1,
    digest: `d-${id}`,
    recordedAt,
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

describe("the Library feed's refusals", () => {
  it("[LIBRARY-024|test|a-refusing-computer-is-named] shows the other computer's rows and names the one that refused", () => {
    const feed = run([
      asked,
      { type: "fetching", asked: 1, gatewayId: "a" },
      { type: "fetching", asked: 1, gatewayId: "b" },
      { type: "refused", asked: 1, gatewayId: "a", refusal: "forbidden" },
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

  it("[LIBRARY-024|test|chats-still-being-added] says so while a computer's listing is not whole", () => {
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
