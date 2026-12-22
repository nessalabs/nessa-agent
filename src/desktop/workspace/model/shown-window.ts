/**
 * What the window shows, as the person's agents are told it (`read_window`
 * on the gateway): the arrangement, which side columns are drawn, what fills
 * the content region, the focused chat's right panel, and the panes left to
 * right, each column top to
 * bottom, each with its share of the room and what it shows. Built from the
 * window's own state (`application/usecases/window.ts`); the window is the
 * one authority for it, so the gateway keeps whatever it last said.
 *
 * Conversations are named by id only: their titles and agents are the
 * gateway's to say, read when an agent asks.
 */
import type { WidgetRef } from "../../widgets/model/widget-ref"
import type { AppViewRef } from "./pane-item"

/** The layouts that draw the workspace's panes. */
export type WindowArrangement = "columns" | "sidebar"

/** What one pane shows. A new kind of pane (a file, say) is a new kind here. */
export type ShownItem =
  | { readonly kind: "conversation"; readonly sessionId: string }
  /** A new session the person has not started yet. */
  | { readonly kind: "draft" }
  | { readonly kind: "widget"; readonly widget: WidgetRef }
  /** One of the person's terminals, named by nothing: agents never read one. */
  | { readonly kind: "terminal" }
  | { readonly kind: "app"; readonly app: AppViewRef }

export interface ShownPane {
  /** Its share of its column's height, in whole percent. */
  readonly heightPercent: number
  readonly focused: boolean
  readonly item: ShownItem
}

export interface ShownColumn {
  /** Its share of the panes' width, in whole percent. */
  readonly widthPercent: number
  readonly panes: readonly ShownPane[]
}

/** The focused chat's right panel, as the person's agents are told it. */
export interface ShownPanel {
  /** Whether the panel is drawn. Closed, its tabs are not on screen. */
  readonly open: boolean
  /** That chat's tabs, in the order they were opened. Empty when it has none. */
  readonly tabs: readonly WidgetRef[]
  /** The tab in front: one of `tabs`, or none when there are none. */
  readonly front: WidgetRef | null
}

export interface ShownWindow {
  readonly arrangement: WindowArrangement
  /** Whether the sidebar is drawn. */
  readonly sidebar: boolean
  /** Whether the session list is drawn; never in the sidebar arrangement, which has none. */
  readonly sessionList: boolean
  readonly showing:
    | { readonly kind: "panes" }
    | { readonly kind: "agents" }
    | { readonly kind: "widget"; readonly widget: WidgetRef }
  /** The focused chat's right panel. Another chat's is said when that chat is focused. */
  readonly panel: ShownPanel
  readonly columns: readonly ShownColumn[]
}

/** Shares relative to their siblings, as whole percents of their sum. */
export function percents(shares: readonly number[]): number[] {
  const total = shares.reduce((sum, share) => sum + share, 0)
  return shares.map((share) =>
    total > 0 ? Math.min(100, Math.max(0, Math.round((share / total) * 100))) : 0,
  )
}
