import { describe, expect, it } from "vitest"
import type { DocEnded } from "./doc"
import {
  liveOpening,
  liveShown,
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
  ...reasons.map((reason) => ({ type: "ended", reason }) as const),
]

type Step = typeof liveShown
interface Seen {
  readonly shown: LiveShown
  readonly joined: boolean
  readonly mayWrite: boolean
  readonly ended: DocEnded | undefined
}

function told(seen: Seen, event: LiveShownEvent, step: Step): Seen {
  const shown = step(seen.shown, event)
  if (seen.ended !== undefined) return { ...seen, shown }
  switch (event.type) {
    case "joined":
      return { ...seen, shown, joined: true, mayWrite: event.canWrite }
    case "access":
      return { ...seen, shown, mayWrite: seen.joined && event.canWrite }
    case "status":
      return { ...seen, shown }
    case "ended":
      return { ...seen, shown, ended: event.reason }
  }
}

function broken({ shown, joined, mayWrite, ended }: Seen): string | undefined {
  if ((shown.at === "alone") !== (ended !== undefined && !joined))
    return "alone only when refused before any join"
  if ((shown.at === "over") !== (ended !== undefined && joined))
    return "over only when it ended after a join"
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
    joined: false,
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
      "takes the last reason",
      (state, event) =>
        event.type === "ended" && state.at === "over"
          ? { at: "over", reason: event.reason }
          : liveShown(state, event),
    ],
  ])("[LIVEUI-001|test|every-order] catches a view that %s", (_, step) => {
    expect(search(step).fault).toBeDefined()
  })

  it("[LIVEUI-001|test|refused-first] shows a document that was never joined the old way", () => {
    for (const reason of reasons)
      expect(liveShown(liveOpening, { type: "ended", reason })).toEqual({ at: "alone" })
  })
})
