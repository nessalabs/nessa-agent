import { expect, it } from "vitest"
import { checkReachable } from "../../model/check-reachable"
import {
  keptPage,
  stepPreview,
  type LinkPreview,
  type LinkPreviewEvent,
} from "./link-preview"

const ids = ["a", "b", "c"]
const urls = ["https://one.test/", "https://two.test/"]

const events: readonly LinkPreviewEvent[] = ids.flatMap((id) => [
  { kind: "opened", id, url: urls[0]!, private: id === "b" },
  ...urls.map((url) => ({ kind: "moved", id, url, title: url }) as const),
  { kind: "closed", id } as const,
])

interface World {
  readonly preview: LinkPreview | null
  readonly last: string | null
  readonly open: boolean
}

it("[LINKPOP-003|unit|every-state] shows only the link clicked last and ignores an earlier pop-up", () => {
  const answer = checkReachable<World, LinkPreviewEvent>({
    initial: { preview: null, last: null, open: false },
    actions: events,
    step: (world, event) => ({
      preview: stepPreview(world.preview, event),
      last: event.kind === "opened" ? event.id : world.last,
      open:
        event.kind === "opened" ||
        (world.open && !(event.kind === "closed" && event.id === world.last)),
    }),
    invariants: [
      {
        name: "the last link clicked is the one shown",
        check: ({ preview, last, open }) =>
          (open ? last : null) === (preview?.id ?? null),
      },
      {
        name: "a pop-up keeps how it was opened",
        check: ({ preview }) =>
          preview === null ||
          (preview.private === (preview.id === "b") && preview.asked === urls[0]),
      },
    ],
  })
  expect(answer).toMatchObject({ ok: true, truncated: false })
  expect(answer.visited).toBeGreaterThan(9)
})

it("[LINKPOP-003|unit|same-reference] answers the same pop-up when nothing about it changed", () => {
  const open = stepPreview(null, { kind: "opened", id: "a", url: urls[0]! })
  expect(stepPreview(open, { kind: "moved", id: "a", url: urls[0]!, title: null })).toBe(
    open,
  )
  expect(stepPreview(open, { kind: "closed", id: "b" })).toBe(open)
})

it("[LINKPOP-004|unit|forwarded-page] keeps the cloud address of the page shown when it came through a cloud port", () => {
  const asked = stepPreview(null, {
    kind: "opened",
    id: "a",
    url: "http://localhost:3000/app",
  })
  const at = { kind: "moved", id: "a", title: "Settings" } as const
  const preview = stepPreview(asked, {
    ...at,
    url: "http://127.0.0.1:61234/settings?mode=edit#name",
    cloud: "http://localhost:3000/settings?mode=edit#name",
  })
  expect(keptPage(preview!)).toEqual({
    url: "http://localhost:3000/settings?mode=edit#name",
    private: false,
    live: false,
  })
  const away = stepPreview(preview, { ...at, url: urls[0]! })
  expect(
    keptPage(away!),
    "its history still leads through the pop-up's cloud port",
  ).toEqual({ url: urls[0], private: false, live: false })
  const never = stepPreview(asked, { ...at, url: urls[0]! })
  expect(keptPage(never!)).toEqual({ url: urls[0], private: false, live: true })
})
