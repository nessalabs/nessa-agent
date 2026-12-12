import { describe, expect, it } from "vitest"
import {
  noSighting,
  planPillShows,
  sightPlan,
  type PlanSighting,
  type PlanSightingEvent,
} from "./plan-sighting"

const cards = [1, 2]
const events: PlanSightingEvent[] = cards.flatMap((card) => [
  { kind: "drawn", card },
  { kind: "gone", card },
  { kind: "observed", card, inView: true },
  { kind: "observed", card, inView: false },
])

function* sequences(length: number): Generator<PlanSightingEvent[]> {
  if (length === 0) {
    yield []
    return
  }
  for (const shorter of sequences(length - 1))
    for (const event of events) yield [...shorter, event]
}

function expected(sequence: readonly PlanSightingEvent[]): PlanSighting {
  let card: number | null = null
  let seen: "unknown" | "seen" | "away" = "unknown"
  for (const event of sequence) {
    if (event.kind === "drawn") {
      card = event.card
      seen = "unknown"
    } else if (event.card !== card) continue
    else if (event.kind === "gone") card = null
    else seen = event.inView ? "seen" : "away"
  }
  return card === null ? noSighting : { card, seen }
}

describe("plan sighting", () => {
  it("follows only the card drawn last and drops anything said about another", () => {
    for (let length = 0; length <= 5; length++)
      for (const sequence of sequences(length))
        expect(sequence.reduce(sightPlan, noSighting)).toEqual(expected(sequence))
  })

  it("shows the pill with no place in the chat, and with a place only once its card was seen away", () => {
    const states: PlanSighting[] = [
      noSighting,
      { card: 1, seen: "unknown" },
      { card: 1, seen: "seen" },
      { card: 1, seen: "away" },
    ]
    for (const plan of [false, true])
      for (const placed of [false, true])
        for (const state of states)
          expect(planPillShows(plan, placed, state)).toBe(
            plan && (!placed || (state.card !== null && state.seen === "away")),
          )
  })
})
