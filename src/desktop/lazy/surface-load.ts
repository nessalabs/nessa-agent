export type SurfaceLoad =
  | { readonly kind: "idle" }
  | { readonly kind: "loading" }
  | { readonly kind: "ready" }
  | { readonly kind: "failed" }

export type SurfaceLoadEvent =
  | { readonly type: "request" }
  | { readonly type: "resolved" }
  | { readonly type: "rejected" }

export interface SurfaceLoadStep {
  readonly state: SurfaceLoad
  readonly start: boolean
}

export const idleSurface: SurfaceLoad = { kind: "idle" }

export function surfaceLoadStep(
  state: SurfaceLoad,
  event: SurfaceLoadEvent,
): SurfaceLoadStep {
  const stay = { state, start: false }
  switch (event.type) {
    case "request":
      return state.kind === "idle" ? { state: { kind: "loading" }, start: true } : stay
    case "resolved":
      return state.kind === "loading" ? { state: { kind: "ready" }, start: false } : stay
    case "rejected":
      return state.kind === "loading" ? { state: { kind: "failed" }, start: false } : stay
  }
}
