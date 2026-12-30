import { describe, expect, it } from "vitest"
import { reachableStates } from "./check-reachable"
import {
  noCard,
  shownAt,
  shownTab,
  stepCard,
  type HoverCard,
  type HoverCardEvent,
} from "./hover-card"

const places = ["a", "b"] as const
const fronts = [undefined, "a", "b"] as const

const events: readonly HoverCardEvent[] = [
  ...places.flatMap((at) =>
    fronts.map((front) => ({ kind: "enter", at, ...(front ? { front } : {}) }) as const),
  ),
  ...places.flatMap((at) =>
    (["elapse", "lapse", "gone"] as const).map((kind) => ({ kind, at }) as const),
  ),
  ...(["leave", "part", "stay", "cool", "select", "shut"] as const).map(
    (kind) => ({ kind }) as const,
  ),
]

const reached = reachableStates<HoverCard, HoverCardEvent>({
  initial: noCard,
  actions: events,
  step: stepCard,
})

const steps = reached.states.flatMap(({ state }) =>
  events.map((event) => ({ state, event, next: stepCard(state, event) })),
)

describe("a card shown when pointing at something", () => {
  it("[CHATCARD-001|unit|reached] every state is explored", () => {
    expect(reached.truncated).toBe(false)
    expect(new Set(reached.states.map(({ state }) => state.kind))).toEqual(
      new Set(["idle", "wait", "shown", "parting"]),
    )
  })

  it("[CHATCARD-001|unit|opens] opens only for the place waited on, or at once while warm", () => {
    for (const { state, event, next } of steps) {
      if (shownAt(next) === null || shownAt(next) === shownAt(state)) continue
      const instant = event.kind === "enter" && event.at === shownAt(next) && state.warm
      const waited =
        event.kind === "elapse" &&
        state.kind === "wait" &&
        state.at === event.at &&
        event.at === shownAt(next)
      expect(instant || waited, JSON.stringify({ state, event, next })).toBe(true)
    }
  })

  it("[CHATCARD-001|unit|late-timer] a timer of another place or an earlier wait changes nothing", () => {
    for (const { state, event, next } of steps) {
      if (event.kind === "elapse" && !(state.kind === "wait" && state.at === event.at))
        expect(next).toBe(state)
      if (event.kind === "lapse" && !(state.kind === "parting" && state.at === event.at))
        expect(next).toBe(state)
    }
  })

  it("[CHATCARD-001|unit|closes] closes on a press, a scroll, Escape and when its place goes", () => {
    for (const { state, event, next } of steps) {
      if (event.kind === "select" || event.kind === "leave" || event.kind === "shut")
        expect(next.kind).toBe("idle")
      if (event.kind === "shut") expect(next.warm).toBe(false)
      if (event.kind === "gone" && next.kind !== "idle")
        expect(next.at).not.toBe(event.at)
      if (event.kind === "part" && state.kind === "wait") expect(next.kind).toBe("idle")
    }
  })

  it("[CHATCARD-001|unit|stays] a pointer that comes back keeps the same card", () => {
    for (const { state, event, next } of steps) {
      if (state.kind !== "parting") continue
      if (event.kind === "stay" || (event.kind === "enter" && !event.front)) {
        expect(next.kind).toBe("shown")
        if (event.kind === "stay") expect(shownAt(next)).toBe(state.at)
      }
    }
  })

  it("a card is on screen only while warm, and the front is never carded", () => {
    for (const { state, event, next } of steps) {
      if (shownAt(state) !== null) expect(state.warm).toBe(true)
      if (event.kind === "enter" && event.at === event.front)
        expect(next.kind).toBe("idle")
    }
  })

  it("never names the front tab or a closed one as shown", () => {
    const card: HoverCard = { kind: "shown", at: "a", warm: true }
    expect(shownTab(card, "a", new Set(["a", "b"]))).toBeNull()
    expect(shownTab(card, "lead", new Set(["b"]))).toBeNull()
    expect(shownTab(card, "lead", new Set(["a"]))).toBe("a")
  })
})
