import type { WidgetRef } from "../../widgets/model/widget-ref"
import type { AppViewRef } from "./pane-item"

export type WindowArrangement = "columns" | "sidebar"

export type ShownItem =
  | { readonly kind: "conversation"; readonly sessionId: string }
  | { readonly kind: "draft" }
  | { readonly kind: "widget"; readonly widget: WidgetRef }
  | { readonly kind: "terminal" }
  | { readonly kind: "app"; readonly app: AppViewRef }

export interface ShownPane {
  readonly heightPercent: number
  readonly focused: boolean
  readonly item: ShownItem
}

export interface ShownColumn {
  readonly widthPercent: number
  readonly panes: readonly ShownPane[]
}

export interface ShownPanel {
  readonly open: boolean
  readonly tabs: readonly WidgetRef[]
  readonly front: WidgetRef | null
}

export interface ShownWindow {
  readonly arrangement: WindowArrangement
  readonly sidebar: boolean
  readonly sessionList: boolean
  readonly showing:
    | { readonly kind: "panes" }
    | { readonly kind: "agents" }
    | { readonly kind: "widget"; readonly widget: WidgetRef }
  readonly panel: ShownPanel
  readonly columns: readonly ShownColumn[]
}

export function percents(shares: readonly number[]): number[] {
  const total = shares.reduce((sum, share) => sum + share, 0)
  return shares.map((share) =>
    total > 0 ? Math.min(100, Math.max(0, Math.round((share / total) * 100))) : 0,
  )
}
