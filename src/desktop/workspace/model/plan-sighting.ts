export type PlanPlace = "seen" | "near" | "far"

export type PlanSeen = "unknown" | PlanPlace

export type PlanSighting =
  { readonly card: null } | { readonly card: number; readonly seen: PlanSeen }

export type PlanSightingEvent =
  | { readonly kind: "drawn"; readonly card: number }
  | { readonly kind: "gone"; readonly card: number }
  | { readonly kind: "observed"; readonly card: number; readonly place: PlanPlace }

export type PlanPillAction = "hidden" | "scroll" | "float"

export const noSighting: PlanSighting = Object.freeze({ card: null })

export function sightPlan(state: PlanSighting, event: PlanSightingEvent): PlanSighting {
  switch (event.kind) {
    case "drawn":
      return { card: event.card, seen: "unknown" }
    case "gone":
      return state.card === event.card ? noSighting : state
    case "observed":
      return state.card === event.card ? { card: event.card, seen: event.place } : state
  }
}

export function planPillAction(sighting: PlanSighting): PlanPillAction {
  if (sighting.card === null) return "float"
  switch (sighting.seen) {
    case "unknown":
    case "seen":
      return "hidden"
    case "near":
      return "scroll"
    case "far":
      return "float"
  }
}
