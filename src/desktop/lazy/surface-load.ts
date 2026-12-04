export type SurfaceLoad =
  | { readonly kind: "idle" }
  | { readonly kind: "loading"; readonly attempt: number }
  | { readonly kind: "ready"; readonly attempt: number }
  | { readonly kind: "failed"; readonly attempt: number }

export type SurfaceLoadEvent =
  | { readonly type: "request" }
  | { readonly type: "resolved"; readonly attempt: number }
  | { readonly type: "rejected"; readonly attempt: number }

export interface SurfaceLoadStep {
  readonly state: SurfaceLoad
  readonly start: number | undefined
}

export const idleSurface: SurfaceLoad = { kind: "idle" }

export function surfaceLoadStep(
  state: SurfaceLoad,
  event: SurfaceLoadEvent,
): SurfaceLoadStep {
  const stay = { state, start: undefined }
  switch (event.type) {
    case "request": {
      if (state.kind === "loading" || state.kind === "ready") return stay
      const attempt = state.kind === "idle" ? 1 : state.attempt + 1
      return { state: { kind: "loading", attempt }, start: attempt }
    }
    case "resolved":
      return state.kind === "loading" && state.attempt === event.attempt
        ? { state: { kind: "ready", attempt: event.attempt }, start: undefined }
        : stay
    case "rejected":
      return state.kind === "loading" && state.attempt === event.attempt
        ? { state: { kind: "failed", attempt: event.attempt }, start: undefined }
        : stay
  }
}
