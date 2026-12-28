import { describe, expect, it } from "vitest"
import type { DocEnded } from "./doc"
import {
  liveOpening,
  liveShown,
  isLive,
  offersEditing,
  type LiveShown,
  type LiveShownEvent,
} from "./shown"

const reasons: readonly DocEnded[] = ["no_access", "deleted", "failed"]
const events: readonly LiveShownEvent[] = [
  ...[true, false].flatMap((canWrite) => [
    { type: "joined", canWrite } as const,
    { type: "access", canWrite } as const,
  ]),
  { type: "status", status: "away" },
  { type: "status", status: "together" },
  { type: "not_live" },
  ...[true, false].flatMap((waits) =>
    [true, false].map((editing) => ({ type: "draft", waits, editing }) as const),
  ),
  ...reasons.map((reason) => ({ type: "ended", reason }) as const),
]

type Step = typeof liveShown
interface Seen {
  readonly shown: LiveShown
  readonly drafting: boolean
  readonly joined: boolean
  readonly refused: boolean
  readonly mayWrite: boolean
  readonly ended: DocEnded | undefined
}

function told(seen: Seen, event: LiveShownEvent, step: Step): Seen {
  const shown = step(seen.shown, event)
  if (seen.ended !== undefined || seen.refused) return { ...seen, shown }
  if (event.type === "draft")
    return {
      ...seen,
      shown,
      drafting: !seen.joined && (event.waits || (seen.drafting && event.editing)),
    }
  if (seen.drafting) return { ...seen, shown }
  switch (event.type) {
    case "joined":
      return { ...seen, shown, joined: true, mayWrite: event.canWrite }
    case "access":
      return { ...seen, shown, mayWrite: seen.joined && event.canWrite }
    case "status":
      return { ...seen, shown }
    case "not_live":
      return { ...seen, shown, refused: !seen.joined }
    case "ended":
      return { ...seen, shown, ended: event.reason }
  }
}

function broken({
  shown,
  drafting,
  joined,
  refused,
  mayWrite,
  ended,
}: Seen): string | undefined {
  if ((shown.at === "alone") !== refused) return "alone only when refused before any join"
  if ((shown.at === "drafting") !== drafting)
    return "the old way until the draft is finished, and never once joined"
  if (isLive(shown) === (refused || drafting)) return "live unless refused or drafting"
  if (refused || drafting) return undefined
  if ((shown.at === "over") !== (ended !== undefined)) return "over once it ended"
  if (shown.at === "over" && shown.reason !== ended) return "the first reason stays"
  if (ended === undefined && joined !== (shown.at === "shared"))
    return "shared once joined"
  if (ended === undefined && joined && offersEditing(shown) !== mayWrite)
    return "Edit follows access, and not the connection"
  if (ended !== undefined && offersEditing(shown)) return "no live editing after the end"
  return undefined
}

function search(step: Step) {
  const start: Seen = {
    shown: liveOpening,
    drafting: false,
    joined: false,
    refused: false,
    mayWrite: false,
    ended: undefined,
  }
  const found = new Map([[JSON.stringify(start), start]])
  for (const seen of found.values()) {
    const fault = broken(seen)
    if (fault !== undefined) return { fault, states: found.size }
    for (const event of events) {
      const next = told(seen, event, step)
      const key = JSON.stringify(next)
      if (!found.has(key)) found.set(key, next)
    }
  }
  return { fault: undefined, states: found.size }
}

describe("what the view shows of a live document", () => {
  it("[LIVEUI-001|test|every-order] keeps to the chart in every order of events", () => {
    const { fault, states } = search(liveShown)
    expect(fault).toBeUndefined()
    expect(states).toBeGreaterThan(8)
  })

  it.each<[string, Step]>([
    [
      "falls back after it was shared",
      (state, event) =>
        event.type === "ended" ? { at: "alone" } : liveShown(state, event),
    ],
    [
      "comes back after the end",
      (state, event) =>
        event.type === "joined"
          ? { at: "shared", mayWrite: event.canWrite, status: "together" }
          : liveShown(state, event),
    ],
    [
      "stops the typing when the connection is lost",
      (state, event) =>
        event.type === "status" && state.at === "shared" && event.status === "away"
          ? { ...state, mayWrite: false }
          : liveShown(state, event),
    ],
    [
      "leaves the live text for a draft",
      (state, event) =>
        event.type === "draft" && event.waits && state.at === "shared"
          ? { at: "drafting" }
          : liveShown(state, event),
    ],
    [
      "takes the editor away when a draft is saved while someone types",
      (state, event) =>
        event.type === "draft" && !event.waits && state.at === "drafting"
          ? liveOpening
          : liveShown(state, event),
    ],
    [
      "takes the last reason",
      (state, event) =>
        event.type === "ended" && state.at === "over"
          ? { at: "over", reason: event.reason }
          : liveShown(state, event),
    ],
  ])("[LIVEUI-001|test|every-order] catches a view that %s", (_, step) => {
    expect(search(step).fault).toBeDefined()
  })

  it("[LIVEUI-001|test|ended-while-opening] is over when it ended before the first join was read", () => {
    for (const reason of reasons)
      expect(liveShown(liveOpening, { type: "ended", reason })).toEqual({
        at: "over",
        reason,
      })
  })
})
