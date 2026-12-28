import { expect, it } from "vitest"
import type { KeptDoc } from "../../live-docs"
import { everything } from "./library-ask"
import { noFeed, rowsDrawn, stepLibraryFeed, toFetch } from "./library-feed"
import { keptRows } from "./library-kept"

const doc = (
  name: string,
  recordedAt: number,
  openedAt: number,
  gatewayId = "home",
): KeptDoc => ({
  gatewayId,
  artifactId: name,
  about: {
    name: `${name}.md`,
    mediaType: "text/markdown",
    size: 1,
    version: 2,
    digest: name,
    recordedAtMs: recordedAt,
    openedAt,
    publisher: "agent",
    conversationId: "chat",
  },
})
const kept = [doc("Trip", 1, 9), doc("Budget", 5, 6), doc("Other", 7, 7, "work")]
const names = (rows: readonly { name: string }[]) => rows.map(({ name }) => name)

it("[DOCAWAY-005|test|found-by-name] finds what is kept by name and kind, in the order asked for", () => {
  expect(names(keptRows(everything, kept, "home"))).toEqual(["Budget.md", "Trip.md"])
  expect(names(keptRows({ ...everything, sort: "recent" }, kept, "home"))).toEqual([
    "Trip.md",
    "Budget.md",
  ])
  const find = (question: Partial<typeof everything>) =>
    names(keptRows({ ...everything, ...question }, kept, "home"))
  expect(find({ query: " tRi " })).toEqual(["Trip.md"])
  expect(find({ type: "document" })).toHaveLength(2)
  expect(find({ type: "page" })).toEqual([])
  expect(find({ app: "maps" })).toEqual([])
  expect(find({ from: "shared" })).toEqual([])
  expect(find({ scope: { kind: "project", project: "p" } })).toEqual([])
})

it("[DOCAWAY-005|test|listed-while-away] shows them among the rows of the gateways that answer, and asks nothing for them", () => {
  const ask = { sort: "newest" as const, limit: 60 }
  const row = (gatewayId: string, artifactId: string, recordedAt: number) => ({
    ...keptRows(everything, [doc(artifactId, recordedAt, 0, gatewayId)], gatewayId)[0]!,
  })
  const asked = stepLibraryFeed(noFeed, {
    type: "asked",
    question: everything,
    keep: false,
    gateways: [
      { gatewayId: "local", ask },
      { gatewayId: "home", ask: null, kept: keptRows(everything, kept, "home") },
    ],
  })
  expect(toFetch(asked).map(({ gatewayId }) => gatewayId)).toEqual(["local"])
  const answered = stepLibraryFeed(
    stepLibraryFeed(asked, { type: "fetching", asked: 1, gatewayId: "local" }),
    {
      type: "answered",
      asked: 1,
      gatewayId: "local",
      page: { rows: [row("local", "Mine", 3)], whole: true, kinds: ["page"], apps: [] },
    },
  )
  expect(names(rowsDrawn(answered))).toEqual(["Budget.md", "Mine.md", "Trip.md"])
  expect(answered.kinds).toEqual(["document", "page"])
})

it("[DOCAWAY-005|test|answered-again] shows only the gateway's own list once it answered", () => {
  const away = stepLibraryFeed(noFeed, {
    type: "asked",
    question: everything,
    keep: false,
    gateways: [
      { gatewayId: "home", ask: null, kept: keptRows(everything, kept, "home") },
    ],
  })
  expect(rowsDrawn(away)).toHaveLength(2)
  const back = stepLibraryFeed(away, {
    type: "asked",
    question: everything,
    keep: true,
    gateways: [{ gatewayId: "home", ask: { sort: "newest", limit: 60 } }],
  })
  expect(rowsDrawn(back)).toHaveLength(2)
  const answered = stepLibraryFeed(
    stepLibraryFeed(back, { type: "fetching", asked: 2, gatewayId: "home" }),
    {
      type: "answered",
      asked: 2,
      gatewayId: "home",
      page: { rows: [], whole: true, kinds: [], apps: [] },
    },
  )
  expect(rowsDrawn(answered)).toEqual([])
})
