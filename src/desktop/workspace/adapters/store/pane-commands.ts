import type { TurnPlace } from "../../../model/chat-address"
import { browserTabPlugin } from "../../model/chat-panel"
import type { WidgetRef } from "../../../widgets/model/widget-ref"
import type { OpenPlace } from "../../../widgets"
import type { Drop } from "../../../split-panes"
import {
  type Direction,
  type PaneKey,
  type Side,
  type Zone,
} from "../../../split-panes/model/pane-layout"
import type { PaneRoom } from "../../../split-panes/model/pane-sizing"
import { draftOf, paneIds } from "../../application/workspace-state"
import * as panesUseCases from "../../application/usecases/panes"
import { paneItemOf } from "../../model/pane-item"
import type { WorkspaceCommand } from "./commands"
import { workspaceActions } from "./slice"

const {
  channelOpened,
  closeInFront: closedInFront,
  draftCreated,
  openedBeside,
  pageDropped,
  paneClosed,
  paneMoved,
  paneNudged,
  panesFitted,
  sessionDropped,
  showContent,
  widgetOpened,
} = workspaceActions

export function openBeside(options: {
  sessionId: string
  target?: PaneKey
  side?: Side
  replace?: boolean
  turn?: TurnPlace
}): WorkspaceCommand {
  return (dispatch, _getState, { measure }) => {
    dispatch(openedBeside({ ...options, room: measure() }))
  }
}

export function dropSession(options: {
  sessionId: string
  target: PaneKey
  zone: Zone
}): WorkspaceCommand {
  return (dispatch, _getState, { measure }) => {
    dispatch(sessionDropped({ ...options, room: measure() }))
  }
}

export function movePane(options: {
  pane: PaneKey
  target: PaneKey
  zone: Zone
}): WorkspaceCommand {
  return (dispatch, _getState, { measure }) => {
    dispatch(paneMoved({ ...options, room: measure() }))
  }
}

export function nudgePane(options: {
  pane: PaneKey
  direction: Direction
}): WorkspaceCommand {
  return (dispatch, _getState, { measure }) => {
    dispatch(paneNudged({ ...options, room: measure() }))
  }
}

export function fitPanes(): WorkspaceCommand {
  return (dispatch, _getState, { measure }) => {
    const room = measure()
    if (room) dispatch(panesFitted({ room }))
  }
}

export function measureRoom(): WorkspaceCommand<PaneRoom | undefined> {
  return (_dispatch, _getState, { measure }) => measure()
}

export function commitDrop({ carried, target, zone, room }: Drop): WorkspaceCommand {
  return (dispatch) => {
    if (carried.kind === "pane") {
      dispatch(paneMoved({ pane: carried.pane, target, zone, room }))
      return
    }
    const item = paneItemOf(carried.item)
    if (item?.kind === "session")
      dispatch(sessionDropped({ sessionId: item.sessionId, target, zone, room }))
    else if (item?.kind === "page")
      dispatch(pageDropped({ pageId: item.pageId, target, zone, room }))
  }
}

export function canOpenBeside(
  options: { target?: PaneKey; side?: Side } = {},
): WorkspaceCommand<boolean> {
  return (_dispatch, getState, { measure }) =>
    panesUseCases.canOpenBeside(getState().workspace, { ...options, room: measure() })
}

export function canNudge(options: {
  pane: PaneKey
  direction: Direction
}): WorkspaceCommand<boolean> {
  return (_dispatch, getState, { measure }) =>
    panesUseCases.canNudge(getState().workspace, { ...options, room: measure() })
}

export function newSession(
  options: {
    beside?: Side
    target?: PaneKey
    channelId?: string
    fresh?: boolean
  } = {},
): WorkspaceCommand<string | undefined> {
  return (dispatch, getState, { newId, measure }) => {
    const draftId = newId()
    const before = new Set(paneIds(getState().workspace.panes))
    const { fresh = false, ...where } = options
    dispatch(
      draftCreated({
        draftId,
        ...where,
        restore: !fresh,
        room: options.beside ? measure() : undefined,
      }),
    )
    const after = getState().workspace
    if (draftOf(after, draftId)) return draftId
    return paneIds(after.panes).find((id) => !before.has(id) && draftOf(after, id))
  }
}

export function closePane({ pane }: { pane?: PaneKey } = {}): WorkspaceCommand {
  return (dispatch, getState, { newId }) => {
    const panes = getState().workspace.panes
    if (!panes) return
    dispatch(paneClosed({ pane: pane ?? panes.focused, draftId: newId() }))
  }
}

export function closeInFront(): WorkspaceCommand {
  return (dispatch, _getState, { newId }) => {
    dispatch(closedInFront({ draftId: newId() }))
  }
}

export function openWidget({
  widget,
  place,
  origin,
}: {
  widget: WidgetRef
  place: OpenPlace
  origin?: string
}): WorkspaceCommand {
  return (dispatch) => {
    dispatch(
      place === "window"
        ? showContent({ content: { widget } })
        : widgetOpened({ widget, origin }),
    )
  }
}

export function openBrowserTab(origin?: string): WorkspaceCommand {
  return (dispatch, _getState, { newId }) => {
    dispatch(
      openWidget({
        widget: { plugin: browserTabPlugin, id: newId() },
        place: "panel",
        origin,
      }),
    )
  }
}

export function openChannel({
  channelId,
  beside = false,
}: {
  channelId: string
  beside?: boolean
}): WorkspaceCommand {
  return (dispatch, _getState, { newId, measure }) => {
    dispatch(
      channelOpened({
        channelId,
        beside,
        draftId: newId(),
        room: beside ? measure() : undefined,
      }),
    )
  }
}
