import type { Message } from "./transcript"

export type PlanSeen = "unknown" | "seen" | "away"

export type PlanSighting =
  { readonly card: null } | { readonly card: number; readonly seen: PlanSeen }

export type PlanSightingEvent =
  | { readonly kind: "drawn"; readonly card: number }
  | { readonly kind: "gone"; readonly card: number }
  | { readonly kind: "observed"; readonly card: number; readonly inView: boolean }

export const noSighting: PlanSighting = Object.freeze({ card: null })

export function sightPlan(state: PlanSighting, event: PlanSightingEvent): PlanSighting {
  switch (event.kind) {
    case "drawn":
      return { card: event.card, seen: "unknown" }
    case "gone":
      return state.card === event.card ? noSighting : state
    case "observed":
      return state.card === event.card
        ? { card: event.card, seen: event.inView ? "seen" : "away" }
        : state
  }
}

export function planPlaced(messages: readonly Message[]): boolean {
  return messages.some((message) => message.parts.some((part) => part.kind === "plan"))
}

export function planPillShows(
  plan: boolean,
  placed: boolean,
  sighting: PlanSighting,
): boolean {
  if (!plan) return false
  if (!placed) return true
  return sighting.card !== null && sighting.seen === "away"
}
