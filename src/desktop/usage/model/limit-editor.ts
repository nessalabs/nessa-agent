import { microsOf } from "./cost"
import type { LimitPeriod, LimitScope } from "./limits"

export type LimitChange =
  | {
      readonly kind: "set"
      readonly scope: LimitScope
      readonly period: LimitPeriod
      readonly limitMicros: number
    }
  | { readonly kind: "remove"; readonly scope: LimitScope; readonly period: LimitPeriod }

interface Draft {
  readonly scope: LimitScope
  readonly period: LimitPeriod
  readonly draft: string
}

export type LimitEditorState = { readonly seq: number } & (
  | { readonly kind: "closed" }
  | ({ readonly kind: "editing"; readonly refusal?: LimitRefusal } & Draft)
  | ({ readonly kind: "sending"; readonly change: LimitChange } & Draft)
)

export interface LimitRefusal {
  readonly code: string | undefined
  readonly change: LimitChange["kind"]
}

export type LimitEditorEvent =
  | ({ readonly type: "open" } & Draft)
  | { readonly type: "period"; readonly period: LimitPeriod; readonly draft: string }
  | { readonly type: "draft"; readonly draft: string }
  | { readonly type: "save" }
  | { readonly type: "remove" }
  | { readonly type: "cancel" }
  | { readonly type: "settled"; readonly seq: number }
  | { readonly type: "refused"; readonly seq: number; readonly code: string | undefined }

export const closedLimitEditor: LimitEditorState = { kind: "closed", seq: 0 }

export function limitEditorReducer(
  state: LimitEditorState,
  event: LimitEditorEvent,
): LimitEditorState {
  const { seq } = state
  switch (event.type) {
    case "open":
      return state.kind === "sending"
        ? state
        : {
            kind: "editing",
            seq,
            scope: event.scope,
            period: event.period,
            draft: event.draft,
          }
    case "period":
      return state.kind === "editing"
        ? {
            kind: "editing",
            seq,
            scope: state.scope,
            period: event.period,
            draft: event.draft,
          }
        : state
    case "draft":
      return state.kind === "editing"
        ? {
            kind: "editing",
            seq,
            scope: state.scope,
            period: state.period,
            draft: event.draft,
          }
        : state
    case "save": {
      if (state.kind !== "editing") return state
      const limitMicros = microsOf(state.draft)
      if (limitMicros === undefined) return state
      const { scope, period, draft } = state
      return {
        kind: "sending",
        seq: seq + 1,
        scope,
        period,
        draft,
        change: { kind: "set", scope, period, limitMicros },
      }
    }
    case "remove": {
      if (state.kind !== "editing") return state
      const { scope, period, draft } = state
      return {
        kind: "sending",
        seq: seq + 1,
        scope,
        period,
        draft,
        change: { kind: "remove", scope, period },
      }
    }
    case "cancel":
      return state.kind === "editing" ? { kind: "closed", seq } : state
    case "settled":
      return state.kind === "sending" && event.seq === seq
        ? { kind: "closed", seq }
        : state
    case "refused": {
      if (state.kind !== "sending" || event.seq !== seq) return state
      const { scope, period, draft, change } = state
      return {
        kind: "editing",
        seq,
        scope,
        period,
        draft,
        refusal: { code: event.code, change: change.kind },
      }
    }
  }
}
