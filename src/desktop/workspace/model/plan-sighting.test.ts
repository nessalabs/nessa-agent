import { describe, expect, it } from "vitest"
import {
  noSighting,
  planPillAction,
  sightPlan,
  type PlanPlace,
  type PlanSeen,
  type PlanSighting,
  type PlanSightingEvent,
} from "./plan-sighting"

const cards = [1, 2]
const places: PlanPlace[] = ["seen", "near", "far"]
const events: PlanSightingEvent[] = cards.flatMap((card) => [
  { kind: "drawn", card },
  { kind: "gone", card },
  ...places.map((place) => ({ kind: "observed" as const, card, place })),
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
  let seen: PlanSeen = "unknown"
  for (const event of sequence) {
    if (event.kind === "drawn") {
      card = event.card
      seen = "unknown"
    } else if (event.card !== card) continue
    else if (event.kind === "gone") card = null
    else seen = event.place
  }
  return card === null ? noSighting : { card, seen }
}

describe("plan sighting", () => {
  it("follows only the card drawn last and drops anything said about another", () => {
    for (let length = 0; length <= 4; length++)
      for (const sequence of sequences(length))
        expect(sequence.reduce(sightPlan, noSighting)).toEqual(expected(sequence))
  })

  it("hides the pill while the card is in view, scrolls to a near card, and floats the plan otherwise", () => {
    for (let length = 0; length <= 4; length++)
      for (const sequence of sequences(length)) {
        const sighting = sequence.reduce(sightPlan, noSighting)
        const action = planPillAction(sighting)
        if (sighting.card === null) expect(action).toBe("float")
        else if (sighting.seen === "near") expect(action).toBe("scroll")
        else if (sighting.seen === "far") expect(action).toBe("float")
        else expect(action).toBe("hidden")
      }
  })
})
