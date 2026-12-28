import { sameWidget } from "../../../widgets/model/widget-ref"
import { focusedPane } from "../../../split-panes/model/pane-layout"
import { canOpenBeside as canOpenBesideUseCase } from "../../application/usecases/panes"
import { shownWindow } from "../../application/usecases/window"
import {
  entry,
  paneShowingSession,
  sessionIn,
  sessionOf,
  type WorkspaceState,
} from "../../application/workspace-state"
import type { WindowChange, WindowChangeOutcome } from "../../model/window-change"
import {
  closePane,
  focusPane,
  openBeside,
  openSession,
  setPanel,
  showContent,
  showPanelTab,
  toggleSessionList,
  toggleSidebar,
  type WorkspaceCommand,
} from "./commands"

export const PANEL_DRAWN_MS = 1500

export interface WindowChangeStore {
  dispatch<R>(command: WorkspaceCommand<R>): R
  getState(): { workspace: WorkspaceState }
  subscribe(listener: () => void): () => void
}

type Carried = WindowChangeOutcome | { readonly kind: "panel"; readonly open: boolean }

export async function carryOutWindowChange(
  store: WindowChangeStore,
  change: WindowChange,
  after: (ms: number, run: () => void) => () => void,
): Promise<WindowChangeOutcome> {
  const carried = store.dispatch(carryOut(change))
  if (carried.kind !== "panel") return carried
  const drawn = await panelDrawn(store, carried.open, after)
  return drawn ? { kind: "applied" } : { kind: "refused", code: "covered" }
}

export function carryOut(change: WindowChange): WorkspaceCommand<Carried> {
  return (dispatch, getState) => {
    const state = getState().workspace
    const before = JSON.stringify(shownWindow(state))
    const outcome = (): WindowChangeOutcome => ({
      kind:
        JSON.stringify(shownWindow(getState().workspace)) === before
          ? "unchanged"
          : "applied",
    })
    switch (change.kind) {
      case "sidebar":
        dispatch(toggleSidebar({ open: change.open }))
        return outcome()
      case "sessionList":
        if (state.arrangement === "sidebar")
          return { kind: "refused", code: "no_session_list" }
        dispatch(toggleSessionList({ open: change.open }))
        return outcome()
      case "panel":
        if (state.panelOpen === change.open) return { kind: "unchanged" }
        dispatch(setPanel({ open: change.open }))
        return { kind: "panel", open: change.open }
      case "panelTab": {
        const owner = state.panes ? sessionIn(focusedPane(state.panes)) : undefined
        if (owner === undefined) return { kind: "refused", code: "no_session_focused" }
        const panel = entry(state.panels, owner)
        if (!panel?.tabs.some((tab) => sameWidget(tab, change.widget)))
          return { kind: "refused", code: "tab_not_found" }
        dispatch(showPanelTab({ sessionId: owner, widget: change.widget }))
        if (state.panelOpen) return outcome()
        dispatch(setPanel({ open: true }))
        return { kind: "panel", open: true }
      }
      case "show":
        dispatch(showContent({ content: change.view }))
        return outcome()
      case "open": {
        if (!sessionOf(state, change.sessionId))
          return { kind: "refused", code: "session_not_listed" }
        const shown = state.panes && paneShowingSession(state.panes, change.sessionId)
        if (change.place === "here" || shown) {
          dispatch(openSession({ sessionId: change.sessionId }))
          return outcome()
        }
        if (change.place === "beside") {
          dispatch(openBeside({ sessionId: change.sessionId }))
          return outcome()
        }
        const side = change.place === "right" ? "right" : "bottom"
        return dispatch((_dispatch, _getState, { measure }) => {
          const room = measure()
          if (!canOpenBesideUseCase(state, { side, room }))
            return { kind: "refused", code: "no_room" } as const
          dispatch(openBeside({ sessionId: change.sessionId, side, replace: false }))
          return outcome()
        })
      }
      case "focus":
      case "close": {
        const pane = state.panes && paneShowingSession(state.panes, change.sessionId)
        if (!pane) return { kind: "refused", code: "not_on_screen" }
        if (change.kind === "focus") dispatch(focusPane({ pane: pane.key }))
        else dispatch(closePane({ pane: pane.key }))
        return outcome()
      }
    }
  }
}

function panelDrawn(
  store: WindowChangeStore,
  open: boolean,
  after: (ms: number, run: () => void) => () => void,
): Promise<boolean> {
  return new Promise((resolve) => {
    if (store.getState().workspace.panelOpen === open) return resolve(true)
    let cancel = () => {}
    const unsubscribe = store.subscribe(() => {
      if (store.getState().workspace.panelOpen !== open) return
      unsubscribe()
      cancel()
      resolve(true)
    })
    cancel = after(PANEL_DRAWN_MS, () => {
      unsubscribe()
      resolve(store.getState().workspace.panelOpen === open)
    })
  })
}
