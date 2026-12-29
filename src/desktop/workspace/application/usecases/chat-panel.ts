import type { WidgetRef } from "../../../widgets/model/widget-ref"
import { isAppPluginId } from "../../../widgets/app/model/app-ref"
import {
  browserTabPlugin,
  closeInPanel,
  openInPanel,
  showInPanel,
} from "../../model/chat-panel"
import { paneItemKey, widgetItem } from "../../model/pane-item"
import { focusedPane } from "../../../split-panes/model/pane-layout"
import {
  chatHolding,
  entry,
  paneShowingSession,
  sessionIn,
  without,
  type PageStart,
  type WorkspaceState,
} from "../workspace-state"
import { focusPane, openSession } from "./panes"

function focusedSession(state: WorkspaceState): string | undefined {
  return state.panes ? sessionIn(focusedPane(state.panes)) : undefined
}

function ownerInFront(
  state: WorkspaceState,
  origin: string | undefined,
): { state: WorkspaceState; owner: string } | null {
  if (origin === undefined) {
    const owner = focusedSession(state)
    return owner === undefined ? null : { state, owner }
  }
  const chat = chatHolding(state, origin)
  const panes = state.panes
  const pane = panes && paneShowingSession(panes, chat)
  const shown = pane
    ? focusPane(state, pane.key)
    : openSession(state, { sessionId: chat })
  return focusedSession(shown) === chat ? { state: shown, owner: chat } : null
}

export function openWidgetInPanel(
  state: WorkspaceState,
  { widget, origin }: { widget: WidgetRef; origin?: string },
): WorkspaceState {
  const front = ownerInFront(state, origin)
  if (!front) return state
  const { state: shown, owner } = front
  const app = isAppPluginId(widget.plugin)
  const key = paneItemKey(widgetItem(widget))
  return {
    ...shown,
    panels: {
      ...shown.panels,
      [owner]: openInPanel(entry(shown.panels, owner), widget, app),
    },
    panelled:
      app && !shown.panelled.includes(key) ? [...shown.panelled, key] : shown.panelled,
    panelAsked: shown.panelAsked + 1,
  }
}

export function openPageInPanel(
  state: WorkspaceState,
  { id, origin, ...start }: PageStart & { id: string; origin?: string },
): WorkspaceState {
  const shown = openWidgetInPanel(state, {
    widget: { plugin: browserTabPlugin, id },
    origin,
  })
  return shown === state
    ? state
    : { ...shown, pageStarts: { ...shown.pageStarts, [id]: start } }
}

export function setPanel(
  state: WorkspaceState,
  { open }: { open: boolean },
): WorkspaceState {
  return { ...state, panelSet: { count: state.panelSet.count + 1, open } }
}

export function showPanelTab(
  state: WorkspaceState,
  { sessionId, widget }: { sessionId: string; widget: WidgetRef },
): WorkspaceState {
  const panel = entry(state.panels, sessionId)
  if (!panel) return state
  const next = showInPanel(panel, widget)
  return next === panel
    ? state
    : { ...state, panels: { ...state.panels, [sessionId]: next } }
}

export function closePanelTab(
  state: WorkspaceState,
  { sessionId, widget }: { sessionId: string; widget: WidgetRef },
): WorkspaceState {
  const panel = entry(state.panels, sessionId)
  if (!panel) return state
  const next = closeInPanel(panel, widget)
  if (next === panel) return state
  const pageStarts =
    widget.plugin === browserTabPlugin
      ? without(state.pageStarts, widget.id)
      : state.pageStarts
  return {
    ...state,
    pageStarts,
    panels: next
      ? { ...state.panels, [sessionId]: next }
      : without(state.panels, sessionId),
  }
}
