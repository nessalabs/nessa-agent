export type AdminCallState =
  | { readonly kind: "idle"; readonly next: number }
  | { readonly kind: "running"; readonly version: number; readonly next: number }
  | { readonly kind: "refused"; readonly code: string; readonly next: number }
  | { readonly kind: "unavailable"; readonly next: number }

export type AdminCallEvent =
  | { readonly kind: "start" }
  | { readonly kind: "answered"; readonly version: number }
  | { readonly kind: "failed"; readonly version: number; readonly code: string }
  | { readonly kind: "dismiss" }

export const idleCall: AdminCallState = { kind: "idle", next: 1 }

export const notThereCode = "method_not_found"

export function adminCall(state: AdminCallState, event: AdminCallEvent): AdminCallState {
  switch (event.kind) {
    case "start":
      return state.kind === "running"
        ? state
        : { kind: "running", version: state.next, next: state.next + 1 }
    case "answered":
      return state.kind === "running" && state.version === event.version
        ? { kind: "idle", next: state.next }
        : state
    case "failed":
      if (state.kind !== "running" || state.version !== event.version) return state
      return event.code === notThereCode
        ? { kind: "unavailable", next: state.next }
        : { kind: "refused", code: event.code, next: state.next }
    case "dismiss":
      return state.kind === "refused" ? { kind: "idle", next: state.next } : state
  }
}

export const startedVersion = (state: AdminCallState): number | undefined =>
  state.kind === "running" ? state.version : undefined
