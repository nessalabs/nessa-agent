import { describe, expect, it } from "vitest"
import { checkReachable } from "../../model/check-reachable"
import { qualifyEntityId } from "../../workspace/model/gateway-id"
import type { Channel } from "../../workspace/model/workspace-index"
import { everything } from "./library-ask"
import { noFeed, rowsDrawn, stepLibraryFeed, type LibraryFeed } from "./library-feed"
import {
  folderIdOf,
  foldersShown,
  movedAway,
  movesOf,
  nothingMoved,
  rowsShown,
  type LibraryFolder,
  type MovedRows,
} from "./library-folders"
import { libraryStart, projectPlace, type LibraryPlace } from "./library-place"
import type { LibraryRow, LibraryWireRow } from "./library-row"

const wire = (more: Partial<LibraryWireRow> = {}): LibraryWireRow => ({
  conversationId: "c",
  artifactId: "x",
  name: "x.md",
  mediaType: "text/markdown",
  kind: "document",
  size: 1,
  version: 1,
  digest: "d",
  recordedAtMs: 1,
  revision: 1,
  publisher: "agent",
  reach: "own",
  ...more,
})
const row = (more: Partial<LibraryRow> = {}): LibraryRow => ({
  ...wire(),
  gatewayId: "a",
  ...more,
})
const folder = (folderId: string, more: Partial<LibraryFolder> = {}): LibraryFolder => ({
  gatewayId: "a",
  folderId,
  name: folderId,
  reach: "own",
  ...more,
})
const artifacts: LibraryPlace = { ...libraryStart, tab: "artifacts" }
const onA = (channelId: string) => qualifyEntityId("a", channelId)
const channels = [
  { id: onA("p"), name: "p" },
  { id: onA("q"), name: "q" },
] as unknown as readonly Channel[]

type Spot = "f" | "g" | null

interface Placed {
  readonly spot: Spot
  readonly change: number
}

interface World {
  readonly server: Placed
  readonly feed: LibraryFeed
  readonly moved: MovedRows
  readonly listings: readonly { readonly asked: number; readonly placed: Placed }[]
  readonly press: Spot | "none"
  readonly placements: readonly Placed[]
  readonly heard: Placed
  readonly presses: number
  readonly others: number
  readonly refreshes: number
}

type Step =
  | { readonly type: "press"; readonly to: Spot }
  | { readonly type: "applied" }
  | { readonly type: "answered"; readonly at: number }
  | { readonly type: "lost"; readonly at: number }
  | { readonly type: "other"; readonly to: Spot }
  | { readonly type: "refresh" }
  | { readonly type: "listed"; readonly at: number }

interface Rules {
  readonly remember: typeof movedAway
  readonly shown: typeof folderIdOf
}

const asBuilt: Rules = { remember: movedAway, shown: folderIdOf }

const without = <Item>(items: readonly Item[], at: number) =>
  items.filter((_, each) => each !== at)

const putIn = ({ change }: Placed, spot: Spot): Placed => ({ spot, change: change + 1 })

const later = (a: Placed, b: Placed) => (b.change > a.change ? b : a)

function asksAgain(world: World, keep: boolean): World {
  const asked = stepLibraryFeed(world.feed, {
    type: "asked",
    question: everything,
    gateways: [{ gatewayId: "a", ask: { sort: "newest", limit: 1 } }],
    keep,
  })
  const feed = stepLibraryFeed(asked, {
    type: "fetching",
    asked: asked.asked,
    gatewayId: "a",
  })
  return {
    ...world,
    feed,
    listings: [...world.listings, { asked: feed.asked, placed: world.server }],
  }
}

const start: World = asksAgain(
  {
    server: { spot: null, change: 1 },
    feed: noFeed,
    moved: nothingMoved,
    listings: [],
    press: "none",
    placements: [],
    heard: { spot: null, change: 1 },
    presses: 0,
    others: 0,
    refreshes: 0,
  },
  false,
)

function actionsOf(world: World): readonly Step[] {
  const spots: readonly Spot[] = ["f", "g", null]
  return [
    ...(world.press === "none" && world.presses < 2
      ? spots.map((to) => ({ type: "press", to }) as const)
      : []),
    ...(world.press !== "none" ? [{ type: "applied" } as const] : []),
    ...world.placements.flatMap((_, at) => [
      { type: "answered", at } as const,
      { type: "lost", at } as const,
    ]),
    ...(world.others < 1 ? spots.map((to) => ({ type: "other", to }) as const) : []),
    ...(world.refreshes < 1 ? [{ type: "refresh" } as const] : []),
    ...world.listings.map((_, at) => ({ type: "listed", at }) as const),
  ]
}

const takeStep =
  (rules: Rules) =>
  (world: World, step: Step): World | undefined => {
    switch (step.type) {
      case "press":
        return { ...world, press: step.to, presses: world.presses + 1 }
      case "applied": {
        if (world.press === "none") return undefined
        const server = putIn(world.server, world.press)
        return {
          ...world,
          server,
          press: "none",
          placements: [...world.placements, server],
        }
      }
      case "answered": {
        const placed = world.placements[step.at]
        if (!placed) return undefined
        const to = placed.spot === null ? null : { gatewayId: "a", folderId: placed.spot }
        const artifact = { gatewayId: "a", artifactId: "x" }
        return asksAgain(
          {
            ...world,
            placements: without(world.placements, step.at),
            moved: rules.remember(world.moved, { artifact, to }, placed.change),
            heard: later(world.heard, placed),
          },
          true,
        )
      }
      case "lost":
        return asksAgain(
          { ...world, placements: without(world.placements, step.at) },
          true,
        )
      case "other":
        return {
          ...world,
          server: putIn(world.server, step.to),
          others: world.others + 1,
        }
      case "refresh":
        return asksAgain({ ...world, refreshes: world.refreshes + 1 }, true)
      case "listed": {
        const listing = world.listings[step.at]
        if (!listing) return undefined
        const { asked, placed } = listing
        const { spot, change } = placed
        const feed = stepLibraryFeed(world.feed, {
          type: "answered",
          asked,
          gatewayId: "a",
          page: {
            rows: [
              wire(
                spot === null
                  ? { revision: change }
                  : { folderId: spot, revision: change },
              ),
            ],
            whole: true,
          },
        })
        const drawn = rowsDrawn(feed).some((each) => each.revision === change)
        return {
          ...world,
          listings: without(world.listings, step.at),
          feed,
          heard: drawn ? later(world.heard, placed) : world.heard,
        }
      }
    }
  }

const invariantsOf = ({ shown }: Rules) => [
  {
    name: "the latest place the window heard of is shown",
    check: ({ feed, moved, heard }: World) =>
      rowsDrawn(feed).every((each) => shown(each, moved) === heard.spot),
  },
  {
    name: "every artifact can be reached from where it is listed",
    check: ({ feed, moved }: World) =>
      [[folder("f"), folder("g")], [folder("f")], []].every((folders) => {
        const tiles = foldersShown(folders, artifacts, everything, channels)
        const loose = rowsShown(rowsDrawn(feed), tiles, artifacts, everything, moved)
        return rowsDrawn(feed).every(
          (each) =>
            loose.includes(each) ||
            tiles.some((tile) => tile.folderId === folderIdOf(each, moved)),
        )
      }),
  },
]

const check = (rules: Rules) =>
  checkReachable<World, Step>({
    initial: start,
    actions: actionsOf,
    step: takeStep(rules),
    key: (world) => JSON.stringify({ ...world, moved: [...world.moved] }),
    invariants: invariantsOf(rules),
    maxStates: 1_000_000,
  })

const latestPlace = "the latest place the window heard of is shown"

describe("moving artifacts between folders", () => {
  it("[LIBACT-003|test|every-order-of-moves] shows the latest place the window heard of, in every order", () => {
    const result = check(asBuilt)
    expect(result.violation).toBeUndefined()
    expect(result.truncated).toBe(false)
    expect(result.visited).toBeGreaterThan(1_000)
  }, 60_000)

  it("[LIBACT-003|test|no-memory-is-caught] fails when the window forgets what it moved", () => {
    expect(check({ ...asBuilt, remember: (moved) => moved }).violation?.invariant).toBe(
      latestPlace,
    )
  })

  it("[FOLDER-003|test|an-older-answer-is-ignored] fails when a late answer is shown over a newer listing", () => {
    const lastStands: typeof folderIdOf = (row, moved) =>
      folderIdOf({ ...row, revision: 0 }, moved)
    expect(check({ ...asBuilt, shown: lastStands }).violation?.invariant).toBe(
      latestPlace,
    )
  })
})

describe("folders on a screen", () => {
  const folders = [folder("top"), folder("inP", { channelId: "p" })]

  it("[LIBACT-002|test|folders-of-a-place] draws a project's folders on its page and the others on Artifacts", () => {
    const names = (place: LibraryPlace, question = everything) =>
      foldersShown(folders, place, question, channels).map((each) => each.folderId)
    expect(names(artifacts)).toEqual(["top"])
    expect(names(projectPlace(onA("p")))).toEqual(["inP"])
    expect(names(libraryStart)).toEqual([])
    expect(names(artifacts, { ...everything, query: "TO" })).toEqual(["top"])
    expect(names(artifacts, { ...everything, query: "zz" })).toEqual([])
  })

  it("[LIBACT-002|test|narrowed-is-flat] looks inside every folder once anything narrows the list", () => {
    const inside = row({ folderId: "top" })
    const shown = (question: typeof everything, place = artifacts) =>
      rowsShown([inside], [folder("top")], place, question, nothingMoved).length
    expect(shown(everything)).toBe(0)
    expect(shown({ ...everything, query: "x" })).toBe(1)
    expect(shown({ ...everything, type: "document" })).toBe(1)
    expect(shown({ ...everything, from: "mine" })).toBe(1)
    expect(shown({ ...everything, app: "app" })).toBe(1)
    expect(shown(everything, { ...artifacts, where: "published" })).toBe(1)
  })

  it("[LIBACT-002|test|hidden-only-by-its-tile] keeps an artifact whose folder is not drawn here", () => {
    const inside = row({ folderId: "inP" })
    expect(
      rowsShown([inside], [folder("top")], artifacts, everything, nothingMoved),
    ).toEqual([inside])
  })

  it("[LIBACT-004|test|where-it-may-go] offers folders on its own computer that may hold it", () => {
    const others = [
      ...folders,
      folder("inQ", { channelId: "q" }),
      folder("away", { gatewayId: "b" }),
    ]
    const moves = (more: Partial<LibraryRow>) => {
      const { to, outOf } = movesOf(row(more), others, nothingMoved)
      return [to.map((each) => each.folderId), outOf?.folderId]
    }
    expect(moves({ channelId: "p" })).toEqual([["top", "inP"], undefined])
    expect(moves({ channelId: "p", folderId: "inP" })).toEqual([["top"], "inP"])
    expect(moves({})).toEqual([["top"], undefined])
    expect(moves({ reach: "share" })).toEqual([[], undefined])
    expect(moves({ reach: "group" })).toEqual([[], undefined])
    others.push(folder("teams", { reach: "group" }))
    expect(moves({ reach: "group" })).toEqual([["teams"], undefined])
  })
})
