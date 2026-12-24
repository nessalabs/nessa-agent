import { describe, expect, it } from "vitest"
import { everything, type LibraryQuestion } from "./library-ask"
import {
  noFeed,
  rowsDrawn,
  staleCursor,
  stepLibraryFeed,
  toFetch,
  type LibraryFeed,
  type LibraryFeedEvent,
  type LibraryRefusal,
} from "./library-feed"
import type { LibraryWireRow } from "./library-row"
import { libraryKinds, type LibraryKind } from "../../workspace/model/artifact-library"

const gateways = ["a", "b"] as const

function targets(ids: readonly string[]) {
  return ids.map((gatewayId) => ({
    gatewayId,
    ask: { sort: "newest" as const, limit: 1 },
  }))
}

function row(id: string, recordedAt: number, recentAt?: number): LibraryWireRow {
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
    ...(recentAt === undefined ? {} : { recentAt }),
  }
}

const questions: readonly LibraryQuestion[] = [
  everything,
  { ...everything, query: "plan" },
  { ...everything, sort: "recent", query: "recent" },
]

const lists: Readonly<
  Record<string, Readonly<Record<string, readonly LibraryWireRow[]>>>
> = {
  "": { a: [row("a1", 40), row("a2", 20)], b: [row("b1", 30), row("b2", 10)] },
  plan: { a: [row("p1", 10)], b: [row("q1", 50), row("q2", 20)] },
  recent: {
    a: [row("r1", 10, 60), row("r2", 35, 35)],
    b: [row("s1", 50, 50), row("s2", 5, 20)],
  },
}

const kindsBy: Readonly<
  Record<string, Readonly<Record<string, readonly LibraryKind[] | undefined>>>
> = {
  "": { a: ["document"], b: ["image", "document"] },
  plan: { a: ["code"], b: undefined },
  recent: { a: ["video"], b: ["page"] },
}

const appsBy: Readonly<
  Record<string, Readonly<Record<string, readonly string[] | undefined>>>
> = {
  "": { a: ["student-workspace"], b: ["notes", "student-workspace"] },
  plan: { a: [], b: undefined },
  recent: { a: ["notes"], b: [] },
}

function appsOf(question: LibraryQuestion): readonly string[] | null {
  const each = gateways.map((id) => appsBy[question.query]?.[id])
  if (each.some((apps) => apps === undefined)) return null
  return [...new Set(each.flatMap((apps) => apps ?? []))].sort()
}

function kindsOf(question: LibraryQuestion): readonly LibraryKind[] | null {
  const each = gateways.map((id) => kindsBy[question.query]?.[id])
  if (each.some((kinds) => kinds === undefined)) return null
  return libraryKinds.filter((kind) => each.some((kinds) => kinds?.includes(kind)))
}

function listOf(question: LibraryQuestion, gatewayId: string) {
  return lists[question.query]?.[gatewayId] ?? []
}

function keyOf(row: LibraryWireRow, question: LibraryQuestion): number {
  return question.sort === "recent" ? (row.recentAt as number) : row.recordedAtMs
}

function merged(question: LibraryQuestion): readonly string[] {
  const queues = gateways.map((id) => [...listOf(question, id)])
  const out: string[] = []
  for (;;) {
    let pick = -1
    queues.forEach((queue, at) => {
      const head = queue[0]
      const best = pick < 0 ? undefined : queues[pick]?.[0]
      if (head && (!best || keyOf(head, question) > keyOf(best, question))) pick = at
    })
    if (pick < 0) return out
    out.push((queues[pick]?.shift() as LibraryWireRow).artifactId)
  }
}

interface Flight {
  readonly asked: number
  readonly gatewayId: string
  readonly from: number
  readonly question: LibraryQuestion
}

interface World {
  readonly feed: LibraryFeed
  readonly flights: readonly Flight[]
  readonly asks: number
}

function cursorAt(from: number) {
  return { incarnation: "i", seq: from }
}

function moves(world: World, refusals: readonly LibraryRefusal[]): readonly World[] {
  const out: World[] = []
  if (world.asks < 3)
    for (const question of refusals.length > 0 ? [everything] : questions)
      for (const keep of [false, true])
        out.push({
          ...world,
          asks: world.asks + 1,
          feed: stepLibraryFeed(world.feed, {
            type: "asked",
            question,
            gateways: targets(gateways),
            keep: keep && question === world.feed.question,
          }),
        })
  for (const gateway of toFetch(world.feed)) {
    const from = gateway.next === "first" || gateway.next === null ? 0 : gateway.next.seq
    out.push({
      ...world,
      feed: stepLibraryFeed(world.feed, {
        type: "fetching",
        asked: world.feed.asked,
        gatewayId: gateway.gatewayId,
      }),
      flights: [
        ...world.flights,
        {
          asked: world.feed.asked,
          gatewayId: gateway.gatewayId,
          from,
          question: world.feed.question,
        },
      ],
    })
  }
  world.flights.forEach((flight, index) => {
    const list = listOf(flight.question, flight.gatewayId)
    const page = list.slice(flight.from, flight.from + 1)
    const kinds =
      flight.from === 0 ? kindsBy[flight.question.query]?.[flight.gatewayId] : undefined
    const apps =
      flight.from === 0 ? appsBy[flight.question.query]?.[flight.gatewayId] : undefined
    const answer: LibraryFeedEvent = {
      type: "answered",
      asked: flight.asked,
      gatewayId: flight.gatewayId,
      page: {
        rows: page,
        ...(flight.from + 1 < list.length ? { next: cursorAt(flight.from + 1) } : {}),
        whole: true,
        ...(kinds ? { kinds } : {}),
        ...(apps ? { apps } : {}),
      },
    }
    out.push({
      ...world,
      flights: world.flights.filter((_, i) => i !== index),
      feed: stepLibraryFeed(world.feed, answer),
    })
    for (const refusal of refusals)
      out.push({
        ...world,
        flights: world.flights.filter((_, i) => i !== index),
        feed: stepLibraryFeed(world.feed, {
          type: "refused",
          asked: flight.asked,
          gatewayId: flight.gatewayId,
          refusal,
        }),
      })
  })
  out.push({ ...world, feed: stepLibraryFeed(world.feed, { type: "wantMore", rows: 1 }) })
  return out
}

function ids(feed: LibraryFeed) {
  return feed.shown.map((each) => each.artifactId)
}

function explore(
  check: (world: World, before?: World) => void,
  refusals: readonly LibraryRefusal[] = [],
): number {
  const start: World = {
    feed: stepLibraryFeed(noFeed, {
      type: "asked",
      question: everything,
      gateways: targets(gateways),
      keep: false,
    }),
    flights: [],
    asks: 1,
  }
  const seen = new Set<string>()
  const queue = [start]
  while (queue.length > 0) {
    const world = queue.shift() as World
    const key = JSON.stringify(world)
    if (seen.has(key)) continue
    seen.add(key)
    check(world)
    for (const next of moves(world, refusals)) {
      check(next, world)
      queue.push(next)
    }
  }
  return seen.size
}

describe("library feed, every ordering of asks, fetches and answers", () => {
  it("[LIBRARY-022|property|a-late-answer-never-shows] draws only rows of the question asked now", () => {
    const states = explore(({ feed }) => {
      const allowed = new Set(
        gateways.flatMap((id) =>
          listOf(feed.question, id).map((each) => each.artifactId),
        ),
      )
      for (const each of feed.shown) expect(allowed.has(each.artifactId)).toBe(true)
    })
    expect(states).toBeGreaterThan(1000)
  })

  it("[LIBRARY-020|property|every-ordering-shows-the-start-of-the-merge] draws the start of the whole merged list", () => {
    explore(({ feed }) => {
      const whole = merged(feed.question)
      expect(ids(feed)).toEqual(whole.slice(0, feed.shown.length))
    })
  })

  it("[LIBRARY-020|property|every-row-once-when-done] draws every row once no computer has more", () => {
    explore(({ feed, flights }) => {
      const shown = ids(feed)
      expect(new Set(shown).size).toBe(shown.length)
      const finished =
        toFetch(feed).length === 0 &&
        feed.gateways.every((gateway) => gateway.next === null && !gateway.loading)
      if (finished && flights.length === 0) expect(shown).toEqual(merged(feed.question))
    })
  })

  it("[LIBRARY-022|property|a-refresh-keeps-rows-until-answered] never draws fewer rows of a question than it did, and still reads while it keeps old ones", () => {
    const states = explore(
      ({ feed }, before) => {
        if (feed.held === null) expect(rowsDrawn(feed)).toBe(feed.shown)
        const refreshed = before?.feed.asked === feed.asked || feed.held !== null
        if (before?.feed.question === feed.question && refreshed)
          expect(rowsDrawn(feed).length).toBeGreaterThanOrEqual(
            rowsDrawn(before.feed).length,
          )
        if (feed.held === null || staleCursor(feed)) return
        const onItsWay = feed.gateways.some((gateway) => gateway.loading)
        if (!onItsWay) expect(toFetch(feed).length).toBeGreaterThan(0)
      },
      ["failed", "stale-cursor"],
    )
    expect(states).toBeGreaterThan(1000)
  }, 30_000)

  it("[LIBRARY-026|property|the-menu-offers-the-union-once-every-computer-answered] offers the current question's kinds once every computer answered its first page, and only some asked question's kinds before", () => {
    const known = new Set(questions.map((question) => JSON.stringify(kindsOf(question))))
    explore(({ feed }) => {
      expect(known.has(JSON.stringify(feed.kinds)) || feed.kinds?.length === 0).toBe(true)
      if (feed.gateways.every((gateway) => gateway.next !== "first"))
        expect(feed.kinds).toEqual(kindsOf(feed.question))
    })
  })

  it("[PLUGIN-010|property|library-app-menu-offers-apps-that-exist] offers the current question's apps once every computer answered its first page, and only some asked question's apps before", () => {
    const known = new Set(questions.map((question) => JSON.stringify(appsOf(question))))
    explore(({ feed }) => {
      expect(known.has(JSON.stringify(feed.apps)) || feed.apps?.length === 0).toBe(true)
      if (feed.gateways.every((gateway) => gateway.next !== "first"))
        expect(feed.apps).toEqual(appsOf(feed.question))
    })
  })
})
