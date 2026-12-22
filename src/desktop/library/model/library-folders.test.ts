import { describe, expect, it } from "vitest"
import { checkReachable } from "../../model/check-reachable"
import { qualifyEntityId } from "../../workspace/model/gateway-id"
import type { Channel } from "../../workspace/model/workspace-index"
import { everything } from "./library-ask"
import {
  listingDrawn,
  noFeed,
  rowsDrawn,
  stepLibraryFeed,
  type LibraryFeed,
} from "./library-feed"
import {
  folderIdOf,
  foldersShown,
  movedAway,
  movesOf,
  nothingMoved,
  rowsShown,
  stillMoved,
  type LibraryFolder,
  type MovedRows,
} from "./library-folders"
import { libraryStart, projectPlace, type LibraryPlace } from "./library-place"
import type { LibraryRow, LibraryWireRow } from "./library-row"

const wire = (more: Partial<LibraryWireRow> = {}): LibraryWireRow => ({
  conversationId: "c",
  artifactId: "x",
  name: "x.md",
  mimeType: "text/markdown",
  kind: "document",
  size: 1,
  version: 1,
  digest: "d",
  recordedAt: 1,
  change: 1,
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
  ...more,
})
const artifacts: LibraryPlace = { ...libraryStart, tab: "artifacts" }
const onA = (channelId: string) => qualifyEntityId("a", channelId)
const channels = [
  { id: onA("p"), name: "p" },
  { id: onA("q"), name: "q" },
] as unknown as readonly Channel[]

type Spot = "f" | "g" | null

interface World {
  readonly server: Spot
  readonly feed: LibraryFeed
  readonly moved: MovedRows
  readonly answers: readonly { readonly asked: number; readonly spot: Spot }[]
  readonly press: { readonly to: Spot; readonly at: "sent" | "applied" } | null
  readonly settled: boolean
  readonly presses: number
  readonly others: number
  readonly refreshes: number
}

type Step =
  | { readonly type: "press"; readonly to: Spot }
  | { readonly type: "applied" }
  | { readonly type: "done" }
  | { readonly type: "lost" }
  | { readonly type: "other"; readonly to: Spot }
  | { readonly type: "refresh" }
  | { readonly type: "answer"; readonly at: number }
  | { readonly type: "drawn" }

interface Rules {
  readonly overlay: boolean
  readonly listingOf: (feed: LibraryFeed) => number
}

const asBuilt: Rules = { overlay: true, listingOf: listingDrawn }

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
    answers: [...world.answers, { asked: feed.asked, spot: world.server }],
  }
}

const start: World = asksAgain(
  {
    server: null,
    feed: noFeed,
    moved: nothingMoved,
    answers: [],
    press: null,
    settled: true,
    presses: 0,
    others: 0,
    refreshes: 0,
  },
  false,
)

function actionsOf(world: World): readonly Step[] {
  const spots: readonly Spot[] = ["f", "g", null]
  return [
    ...(world.press === null && world.presses < 2
      ? spots.map((to) => ({ type: "press", to }) as const)
      : []),
    ...(world.press?.at === "sent" ? [{ type: "applied" } as const] : []),
    ...(world.press?.at === "applied"
      ? [{ type: "done" } as const, { type: "lost" } as const]
      : []),
    ...(world.others < 1 ? spots.map((to) => ({ type: "other", to }) as const) : []),
    ...(world.refreshes < 1 ? [{ type: "refresh" } as const] : []),
    ...world.answers.map((_, at) => ({ type: "answer", at }) as const),
    { type: "drawn" },
  ]
}

const takeStep =
  (rules: Rules) =>
  (world: World, step: Step): World | undefined => {
    switch (step.type) {
      case "press":
        return {
          ...world,
          press: { to: step.to, at: "sent" },
          presses: world.presses + 1,
          settled: false,
        }
      case "applied":
        return world.press
          ? {
              ...world,
              server: world.press.to,
              press: { ...world.press, at: "applied" },
            }
          : undefined
      case "done": {
        if (!world.press) return undefined
        const { to } = world.press
        const moved = movedAway(
          world.moved,
          {
            kind: "move",
            artifact: { gatewayId: "a", artifactId: "x" },
            to: to === null ? null : { gatewayId: "a", folderId: to },
          },
          world.feed.asked,
        )
        return asksAgain(
          {
            ...world,
            press: null,
            moved: rules.overlay ? moved : world.moved,
            settled: world.server === to,
          },
          true,
        )
      }
      case "lost":
        return asksAgain({ ...world, press: null, settled: false }, true)
      case "other":
        return { ...world, server: step.to, others: world.others + 1, settled: false }
      case "refresh":
        return asksAgain({ ...world, refreshes: world.refreshes + 1 }, true)
      case "answer": {
        const answer = world.answers[step.at]
        if (!answer) return undefined
        return {
          ...world,
          answers: world.answers.filter((_, at) => at !== step.at),
          feed: stepLibraryFeed(world.feed, {
            type: "answered",
            asked: answer.asked,
            gatewayId: "a",
            page: {
              rows: [wire(answer.spot === null ? {} : { folderId: answer.spot })],
              whole: true,
            },
          }),
        }
      }
      case "drawn": {
        const moved = stillMoved(world.moved, rules.listingOf(world.feed))
        return moved === world.moved ? undefined : { ...world, moved }
      }
    }
  }

const invariants = [
  {
    name: "a finished move is never shown undone",
    check: ({ feed, moved, settled, server, presses }: World) =>
      !settled ||
      presses === 0 ||
      rowsDrawn(feed).every((each) => folderIdOf(each, moved) === server),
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
    invariants,
    maxStates: 1_000_000,
  })

describe("moving artifacts between folders", () => {
  it("[LIBACT-003|test|every-order-of-moves] never shows a finished move undone, in every order", () => {
    const result = check(asBuilt)
    expect(result.violation).toBeUndefined()
    expect(result.truncated).toBe(false)
    expect(result.visited).toBeGreaterThan(1_000)
  }, 30_000)

  it("[LIBACT-003|test|no-memory-is-caught] fails when the window forgets what it moved", () => {
    expect(check({ ...asBuilt, overlay: false }).violation?.invariant).toBe(
      "a finished move is never shown undone",
    )
  })

  it("[LIBACT-003|test|early-listing-is-caught] fails when the old listing, held through the refresh, counts as new", () => {
    expect(
      check({ ...asBuilt, listingOf: (feed) => feed.asked }).violation?.invariant,
    ).toBe("a finished move is never shown undone")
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
  })
})
