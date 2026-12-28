import { focusedPane } from "../../../split-panes/model/pane-layout"
import { browserTabPlugin } from "../../model/chat-panel"
import { paneItemOf } from "../../model/pane-item"
import {
  percents,
  type ShownItem,
  type ShownPanel,
  type ShownWindow,
  type WindowArrangement,
} from "../../model/shown-window"
import {
  contentKind,
  draftOf,
  drawnColumns,
  entry,
  sessionIn,
  sessionOf,
  windowWidget,
  type WorkspaceState,
} from "../workspace-state"

export function arrangementShown(
  state: WorkspaceState,
  { arrangement }: { arrangement: WindowArrangement | null },
): WorkspaceState {
  return state.arrangement === arrangement ? state : { ...state, arrangement }
}

export function panelShown(
  state: WorkspaceState,
  { open }: { open: boolean },
): WorkspaceState {
  return state.panelOpen === open ? state : { ...state, panelOpen: open }
}

export function shownWindow(state: WorkspaceState): ShownWindow | null {
  const { arrangement, panes } = state
  if (arrangement === null || panes === null) return null
  const drawn = drawnColumns(state.chrome)
  const widget = windowWidget(state.content)
  const kind = contentKind(state.content)
  const widths = percents(panes.columns.map((column) => column.share))
  return {
    arrangement,
    sidebar: drawn.sidebar,
    sessionList: arrangement === "columns" && drawn.sessionList,
    showing:
      kind === "widget" && widget
        ? { kind, widget }
        : { kind: kind === "agents" ? kind : "panes" },
    panel: shownPanel(state),
    columns: panes.columns.map((column, index) => {
      const heights = percents(column.panes.map((pane) => pane.share))
      return {
        widthPercent: widths[index],
        panes: column.panes.map((pane, row) => ({
          heightPercent: heights[row],
          focused: pane.key === panes.focused,
          item: shownItem(state, pane.item),
        })),
      }
    }),
  }
}

function shownPanel(state: WorkspaceState): ShownPanel {
  const sessionId = state.panes ? sessionIn(focusedPane(state.panes)) : undefined
  const panel = sessionId ? entry(state.panels, sessionId) : undefined
  return panel
    ? { open: state.panelOpen, tabs: panel.tabs, front: panel.front }
    : { open: state.panelOpen, tabs: [], front: null }
}

function shownItem(state: WorkspaceState, key: string): ShownItem {
  const item = paneItemOf(key)
  if (item === null) return { kind: "draft" }
  if (item.kind === "widget") return { kind: "widget", widget: item.widget }
  if (item.kind === "terminal") return { kind: "terminal" }
  if (item.kind === "app") return { kind: "app", app: item.app }
  if (item.kind === "page")
    return { kind: "widget", widget: { plugin: browserTabPlugin, id: item.pageId } }
  if (draftOf(state, item.sessionId) && !sessionOf(state, item.sessionId))
    return { kind: "draft" }
  return { kind: "conversation", sessionId: item.sessionId }
}
