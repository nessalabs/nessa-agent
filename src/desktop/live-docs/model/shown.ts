import type { DocEnded, DocSessionStatus } from "./doc"

export type LiveShown =
  | { readonly at: "opening" }
  | { readonly at: "drafting" }
  | {
      readonly at: "shared"
      readonly mayWrite: boolean
      readonly status: DocSessionStatus
    }
  | { readonly at: "alone" }
  | { readonly at: "over"; readonly reason: DocEnded }

export type LiveShownEvent =
  | { readonly type: "draft"; readonly waits: boolean; readonly editing: boolean }
  | { readonly type: "not_live" }
  | { readonly type: "joined"; readonly canWrite: boolean }
  | { readonly type: "access"; readonly canWrite: boolean }
  | { readonly type: "status"; readonly status: DocSessionStatus }
  | { readonly type: "ended"; readonly reason: DocEnded }

export const liveOpening: LiveShown = { at: "opening" }

export function liveShown(state: LiveShown, event: LiveShownEvent): LiveShown {
  if (state.at === "alone" || state.at === "over") return state
  if (event.type === "draft") {
    if (state.at === "opening" && event.waits) return { at: "drafting" }
    if (state.at === "drafting" && !event.waits && !event.editing) return liveOpening
    return state
  }
  if (state.at === "drafting") return state
  switch (event.type) {
    case "joined":
      return { at: "shared", mayWrite: event.canWrite, status: "together" }
    case "not_live":
      return state.at === "opening" ? { at: "alone" } : state
    case "ended":
      return { at: "over", reason: event.reason }
    case "access":
      return state.at === "shared" ? { ...state, mayWrite: event.canWrite } : state
    case "status":
      return state.at === "shared" ? { ...state, status: event.status } : state
  }
}

export function isLive({ at }: LiveShown): boolean {
  return at !== "drafting" && at !== "alone"
}

export function offersEditing(state: LiveShown): boolean {
  return state.at === "opening" || (state.at === "shared" && state.mayWrite)
}
