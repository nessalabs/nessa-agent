import type { WidgetRef } from "../../widgets/model/widget-ref"

export type OpenPlace = "beside" | "right" | "below" | "here"

export type WindowChange =
  | { readonly kind: "sidebar" | "sessionList" | "panel"; readonly open: boolean }
  | { readonly kind: "panelTab"; readonly widget: WidgetRef }
  | { readonly kind: "show"; readonly view: "panes" | "agents" }
  | { readonly kind: "open"; readonly sessionId: string; readonly place: OpenPlace }
  | { readonly kind: "focus" | "close"; readonly sessionId: string }

export type WindowChangeRefusal =
  | "session_not_listed"
  | "not_on_screen"
  | "tab_not_found"
  | "no_session_list"
  | "no_session_focused"
  | "no_room"
  | "covered"

export type WindowChangeOutcome =
  | { readonly kind: "applied" | "unchanged" }
  | { readonly kind: "refused"; readonly code: WindowChangeRefusal }
