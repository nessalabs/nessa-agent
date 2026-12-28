import type { SetupHandoff, SetupWindowClose } from "../../host"

export interface SetupHandoffState {
  requested: number | undefined
  outcome: SetupHandoff | undefined
  closeFailed: boolean
  attempts: number
  resume: "hand-over" | "record"
}

export const noSetupHandoff: SetupHandoffState = {
  requested: undefined,
  outcome: undefined,
  closeFailed: false,
  attempts: 0,
  resume: "hand-over",
}

export type SetupHandoffEvent =
  | { type: "requested" }
  | { type: "settled"; attempt: number; outcome: SetupHandoff }
  | { type: "retry" }
  | { type: "save-again" }
  | { type: "closed"; close: SetupWindowClose }

export function applySetupHandoff(
  state: SetupHandoffState,
  event: SetupHandoffEvent,
): SetupHandoffState {
  switch (event.type) {
    case "requested":
      return state.requested === undefined
        ? { ...state, requested: state.attempts + 1, attempts: state.attempts + 1 }
        : state
    case "settled":
      return state.requested === event.attempt
        ? { ...state, requested: undefined, outcome: event.outcome }
        : state
    case "retry":
      return { ...noSetupHandoff, attempts: state.attempts }
    case "save-again":
      return { ...noSetupHandoff, attempts: state.attempts, resume: "record" }
    case "closed":
      return { ...state, closeFailed: event.close.outcome === "close-failed" }
  }
}

export function shouldHandOver(state: SetupHandoffState, setupActive: boolean): boolean {
  return !setupActive && state.requested === undefined && state.outcome === undefined
}

export interface HandoffGate {
  claim(): boolean
  release(): void
}

export function createHandoffGate(): HandoffGate {
  let held = false
  return {
    claim: () => {
      if (held) return false
      held = true
      return true
    },
    release: () => {
      held = false
    },
  }
}

export function handoffRejection(cause: unknown): SetupHandoff {
  return { outcome: "panel-unavailable", cause }
}
