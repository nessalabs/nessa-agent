import type { UnknownAction } from "@reduxjs/toolkit"
import type { DesktopDispatch, DesktopState } from "../../../store"
import {
  draftOf,
  entry,
  paneShowingItem,
  sessionOf,
  windowWidget,
  type ContentView,
} from "../../application/workspace-state"
import { parseQualifiedId } from "../../model/gateway-id"
import { paneItemKey, paneItemOf, type PaneItem } from "../../model/pane-item"
import type { PlaceStanding, TrailPlace } from "../../model/window-trail"
import { openAppView, openSession, openTerminal, showContent } from "./commands"
import { selectInActiveWorkspace, selectInFront } from "./selectors"

export interface Drawing {
  readonly item: PaneItem
  readonly split: string | null
}

export interface WindowPlace extends TrailPlace {
  readonly standing: (state: DesktopState) => PlaceStanding
  readonly drawing?: Drawing
  readonly show: (dispatch: DesktopDispatch) => void
}

export type PlaceInFront = (state: DesktopState) => WindowPlace | null

export const samePlace = (one: WindowPlace | null, other: WindowPlace | null) =>
  one?.key === other?.key

export function sameStep(
  state: DesktopState,
  { drawing: was }: WindowPlace,
  { drawing: now }: WindowPlace,
): boolean {
  if (!was || !now) return false
  if (paneItemKey(was.item) === paneItemKey(now.item)) return true
  return (
    was.split !== null &&
    was.split === now.split &&
    itemStanding(state, was.item) === "here"
  )
}

const nothingOpen: WindowPlace = {
  key: "nothing",
  standing: () => "gone",
  show: () => undefined,
}

export const panesPlace: PlaceInFront = (state) => {
  const inFront = selectInFront(state)
  const item = paneItemOf(inFront)
  if (item !== null) return itemPlace(inFront, item)
  return state.workspace.status === "ready" ? nothingOpen : null
}

export const workspacePlace: PlaceInFront = (state) => {
  const { content } = state.workspace
  if (content === "panes") return panesPlace(state)
  return widgetPlace(state) ?? contentPlace("agents", content)
}

export const widgetPlace: PlaceInFront = (state) => {
  const { content } = state.workspace
  const widget = windowWidget(content)
  return (
    widget &&
    contentPlace(`widget:${JSON.stringify([widget.plugin, widget.id])}`, content)
  )
}

const contentPlace = (key: string, content: ContentView): WindowPlace => ({
  key,
  standing: () => "away",
  show: (dispatch) => void dispatch(showContent({ content })),
})

function itemPlace(key: string, item: PaneItem): WindowPlace {
  return {
    key: `pane:${key}`,
    drawing: { item, split: "panes" },
    standing: (state) => itemStanding(state, item),
    show: (dispatch) => {
      const opening = openingOf(item)
      if (opening === null) return
      dispatch(showContent({ content: "panes" }))
      opening(dispatch)
    },
  }
}

export function itemStanding(state: DesktopState, item: PaneItem): PlaceStanding {
  const { content, panes } = state.workspace
  if (content === "panes" && panes !== null && paneShowingItem(panes, item)) return "here"
  return opensAgain(state, item) ? "away" : "gone"
}

function chatOpens(state: DesktopState, sessionId: string): boolean {
  const session = sessionOf(state.workspace, sessionId)
  if (session) return selectInActiveWorkspace(state, session.gatewayId)
  return (
    draftOf(state.workspace, sessionId) !== undefined &&
    selectInActiveWorkspace(state, parseQualifiedId(sessionId).gatewayId)
  )
}

function terminalOpens(state: DesktopState, terminalId: string): boolean {
  const terminal = entry(state.workspace.terminals, terminalId)
  return terminal !== undefined && selectInActiveWorkspace(state, terminal.gatewayId)
}

function opensAgain(state: DesktopState, item: PaneItem): boolean {
  if (item.kind === "session") return chatOpens(state, item.sessionId)
  if (item.kind === "terminal") return terminalOpens(state, item.terminalId)
  return item.kind === "app"
}

export function openingOf(item: PaneItem): ((dispatch: DesktopDispatch) => void) | null {
  switch (item.kind) {
    case "session":
      return opens(openSession({ sessionId: item.sessionId }))
    case "terminal":
      return opens(openTerminal({ terminalId: item.terminalId }))
    case "app":
      return (dispatch) => dispatch(openAppView({ app: item.app, beside: false }))
    case "widget":
    case "page":
      return null
  }
}

const opens = (action: UnknownAction) => (dispatch: DesktopDispatch) =>
  void dispatch(action)
