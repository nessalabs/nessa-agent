import type { WidgetPlace } from "../../model/widget-state"
import type { Initialize } from "./messages"

export type FailedReason = "load" | "server-gone"

export type Lifecycle =
  | { readonly kind: "reading" }
  | { readonly kind: "proxy" }
  | { readonly kind: "loading" }
  | { readonly kind: "initializing"; readonly initialize: Initialize }
  | { readonly kind: "live"; readonly initialize: Initialize }
  | { readonly kind: "ending"; readonly initialize: Initialize }
  | { readonly kind: "failed"; readonly reason: FailedReason }
  | { readonly kind: "gone" }

export type LifecycleEvent =
  | { readonly kind: "read"; readonly outcome: "html" | "unloadable" | "server-gone" }
  | { readonly kind: "proxy-ready" }
  | { readonly kind: "app-left" }
  | { readonly kind: "initialize"; readonly initialize: Initialize }
  | { readonly kind: "initialized" }
  | { readonly kind: "deadline" }
  | { readonly kind: "request-teardown"; readonly place: WidgetPlace }
  | { readonly kind: "teardown-answered" }
  | { readonly kind: "removed" }

export type LifecycleEffect =
  | { readonly kind: "send-document" }
  | { readonly kind: "answer-initialize" }
  | { readonly kind: "tell-call" }
  | { readonly kind: "send-teardown" }
  | { readonly kind: "close-place" }
  | { readonly kind: "deadline"; readonly for: "proxy" | "initialize" | "teardown" }

export interface Step {
  readonly state: Lifecycle
  readonly effects: readonly LifecycleEffect[]
}

export const firstState: Lifecycle = { kind: "reading" }

export function frameOn(state: Lifecycle): boolean {
  switch (state.kind) {
    case "proxy":
    case "loading":
    case "initializing":
    case "live":
    case "ending":
      return true
    case "reading":
    case "failed":
    case "gone":
      return false
  }
}

const stay = (state: Lifecycle): Step => ({ state, effects: [] })

export function advance(state: Lifecycle, event: LifecycleEvent): Step {
  if (state.kind === "gone") return stay(state)
  if (event.kind === "removed") return { state: { kind: "gone" }, effects: [] }
  if (state.kind === "failed") return stay(state)
  switch (event.kind) {
    case "read":
      if (state.kind !== "reading") return stay(state)
      if (event.outcome === "html")
        return {
          state: { kind: "proxy" },
          effects: [{ kind: "deadline", for: "proxy" }],
        }
      return {
        state: {
          kind: "failed",
          reason: event.outcome === "server-gone" ? "server-gone" : "load",
        },
        effects: [],
      }
    case "proxy-ready":
      if (state.kind === "proxy")
        return {
          state: { kind: "loading" },
          effects: [{ kind: "send-document" }, { kind: "deadline", for: "initialize" }],
        }
      if (state.kind === "reading") return stay(state)
      return {
        state: { kind: "failed", reason: "load" },
        effects: [],
      }
    case "app-left":
      if (state.kind === "reading" || state.kind === "proxy") return stay(state)
      return {
        state: { kind: "failed", reason: "load" },
        effects: [],
      }
    case "initialize":
      if (state.kind !== "loading") return stay(state)
      return {
        state: { kind: "initializing", initialize: event.initialize },
        effects: [{ kind: "answer-initialize" }, { kind: "deadline", for: "initialize" }],
      }
    case "initialized":
      if (state.kind !== "initializing") return stay(state)
      return {
        state: { kind: "live", initialize: state.initialize },
        effects: [{ kind: "tell-call" }],
      }
    case "deadline":
      switch (state.kind) {
        case "proxy":
        case "loading":
        case "initializing":
          return {
            state: { kind: "failed", reason: "load" },
            effects: [],
          }
        case "ending":
          return { state: { kind: "gone" }, effects: [{ kind: "close-place" }] }
        default:
          return stay(state)
      }
    case "request-teardown":
      if (state.kind !== "live" || event.place === "inline") return stay(state)
      return {
        state: { kind: "ending", initialize: state.initialize },
        effects: [{ kind: "send-teardown" }, { kind: "deadline", for: "teardown" }],
      }
    case "teardown-answered":
      if (state.kind !== "ending") return stay(state)
      return { state: { kind: "gone" }, effects: [{ kind: "close-place" }] }
  }
}
