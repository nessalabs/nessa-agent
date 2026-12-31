import { describe, expect, it } from "vitest"
import type { AgentView } from "./agent-view"
import { isInView, mostUrgentFirst, waitsForPerson } from "./open-views"
import type { ViewClock } from "./view-timer"

const view = (viewId: string, more: Partial<AgentView>): AgentView => ({
  viewId,
  version: "1.0",
  state: "open",
  kind: "message",
  fallback: "",
  ...more,
})
const timer = (viewId: string, clock: Partial<ViewClock>) =>
  view(viewId, {
    kind: "timer",
    timer: { label: viewId, seconds: 60 },
    clock: { state: "running", revision: 1, lengthMs: 60_000, ...clock },
  })
const key = { name: "KEY", service: "Service", why: "To look" }

describe("open views", () => {
  it("[CHATVIEW-029|test|what-waits] only what the person can still act on waits", () => {
    const waits: [AgentView, boolean][] = [
      [view("message", {}), true],
      [view("answered", { state: "answered" }), false],
      [view("answered-and-open-again", { version: "1.1" }), false],
      [view("changed-by-the-agent", { version: "2.0" }), true],
      [view("ended", { state: "ended" }), false],
      [view("key", { kind: "key", key }), true],
      [view("given", { kind: "key", key, state: "answered" }), false],
      [timer("running", { endsAtMs: 200 }), true],
      [timer("paused", { state: "paused", leftMs: 5 }), true],
      [timer("rang", { state: "finished", openUntilMs: 100 }), true],
      [timer("put-away", { state: "finished" }), false],
      [timer("rang-long-ago", { state: "finished", openUntilMs: 99 }), false],
      [timer("cancelled", { state: "cancelled", openUntilMs: 500 }), false],
      [view("no-clock", { kind: "timer" }), false],
      [view("page", { kind: "page" }), false],
    ]
    for (const [one, expected] of waits)
      expect(waitsForPerson(one, 100), one.viewId).toBe(expected)
  })

  it("[CHATVIEW-029|test|most-urgent-first] a rung timer leads, then the next to ring", () => {
    const views = [
      view("message", {}),
      timer("paused", { state: "paused", leftMs: 1 }),
      timer("later", { endsAtMs: 900 }),
      timer("rang", { state: "finished", endsAtMs: 50, openUntilMs: 1_000 }),
      timer("sooner", { endsAtMs: 300 }),
    ]
    expect(mostUrgentFirst(views).map(({ viewId }) => viewId)).toEqual([
      "rang",
      "sooner",
      "later",
      "message",
      "paused",
    ])
  })

  it("[CHATVIEW-029|test|no-flicker] a card half in view stays as it was", () => {
    for (const half of [0.21, 0.4, 0.59]) {
      expect(isInView(true, half)).toBe(true)
      expect(isInView(false, half)).toBe(false)
    }
    expect(isInView(false, 0.6)).toBe(true)
    expect(isInView(true, 0.2)).toBe(false)
  })
})
