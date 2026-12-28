import type { ModelRef } from "./workspace-index"

export type DefaultsFailure = "invalid" | "not_allowed" | "unavailable"

export type DefaultsState =
  | { readonly kind: "idle"; readonly seq: number }
  | { readonly kind: "saving"; readonly seq: number; readonly model: ModelRef }
  | { readonly kind: "failed"; readonly seq: number; readonly failure: DefaultsFailure }

export type DefaultsEvent =
  | { readonly type: "pick"; readonly model: ModelRef }
  | { readonly type: "saved"; readonly seq: number }
  | { readonly type: "refused"; readonly seq: number; readonly failure: DefaultsFailure }

export const idleDefaults: DefaultsState = { kind: "idle", seq: 0 }

export function defaultsReducer(
  state: DefaultsState,
  event: DefaultsEvent,
): DefaultsState {
  switch (event.type) {
    case "pick":
      return { kind: "saving", seq: state.seq + 1, model: event.model }
    case "saved":
      if (state.kind !== "saving" || event.seq !== state.seq) return state
      return { kind: "idle", seq: state.seq }
    case "refused":
      if (state.kind !== "saving" || event.seq !== state.seq) return state
      return { kind: "failed", seq: state.seq, failure: event.failure }
  }
}

export function shownModel(
  state: DefaultsState,
  stored: ModelRef | undefined,
): ModelRef | undefined {
  return state.kind === "saving" ? state.model : stored
}
