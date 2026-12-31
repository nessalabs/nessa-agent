import type { WorkspaceCommand } from "../../../workspace/adapters/store/commands"
import {
  closePane,
  openSession,
  showContent,
} from "../../../workspace/adapters/store/commands"
import { paneShowingSession } from "../../../workspace/application/workspace-state"
import { paneCount } from "../../../split-panes/model/pane-layout"
import { isGeneral } from "../../model/general-tabs"
import { placesActions, shownTab, tabsOf, type PlacesState } from "./places-slice"
import { pickChat } from "./project-tabs-commands"

type Placed = { readonly issues: { readonly places: PlacesState } }

export function putChatAway(sessionId: string): WorkspaceCommand<() => void> {
  return (dispatch, getState, { newId }) => {
    const { panes } = getState().workspace
    const beside =
      panes && paneCount(panes) > 1 ? paneShowingSession(panes, sessionId) : undefined
    if (beside) dispatch(closePane({ pane: beside.key }))
    const { places } = (getState() as unknown as Placed).issues
    const front = shownTab(places)?.key
    const isShared = (key: string) => {
      const layout = getState().workspace.tabLayouts[key]
      return key !== front && layout ? paneCount(layout) > 1 : false
    }
    const closed: string[] = []
    for (const [project, { tabs }] of Object.entries(places.projects)) {
      const tab = tabs.find(
        (each) =>
          each.kind === "chat" &&
          each.sessionId === sessionId &&
          !isShared(`${project}/${each.id}`),
      )
      if (tab) {
        closed.push(project)
        if (isGeneral(project) && tabs.length === 1)
          dispatch(placesActions.spaceClosed({ space: project }))
        else dispatch(placesActions.tabClosed({ project, tab: tab.id, draftId: newId() }))
      } else if (tabs.some((each) => each.kind === "chats" && each.peek === sessionId))
        dispatch(placesActions.chatPeeked({ project, sessionId: null, draftId: newId() }))
    }
    const parked = places.parking.parked.filter(
      ({ key, tab }) =>
        tab.kind === "chat" && tab.sessionId === sessionId && !isShared(key),
    )
    for (const { key } of parked) dispatch(placesActions.parkedClosed({ key }))
    return () => {
      const [project] = closed
      if (project === undefined) {
        if (parked.length > 0 || beside) void dispatch(openSession({ sessionId }))
        return
      }
      const { places: now } = (getState() as unknown as Placed).issues
      if (tabsOf(now, project).front === "chats")
        dispatch(pickChat(project, sessionId, true))
      else void dispatch(openSession({ sessionId }))
    }
  }
}

export function openReminded(sessionId: string): WorkspaceCommand {
  return (dispatch) => {
    dispatch(showContent({ content: "panes" }))
    void dispatch(openSession({ sessionId }))
  }
}
