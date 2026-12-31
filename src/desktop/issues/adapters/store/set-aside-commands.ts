import type { WorkspaceCommand } from "../../../workspace/adapters/store/commands"
import { openSession, showContent } from "../../../workspace/adapters/store/commands"
import { isGeneral } from "../../model/general-tabs"
import { placesActions, shownTab, tabsOf, type PlacesState } from "./places-slice"
import { pickChat } from "./project-tabs-commands"

type Placed = { readonly issues: { readonly places: PlacesState } }

export interface PutAway {
  readonly reopen: () => void
  readonly hasMovedOn: () => boolean
}

export function putChatAway(sessionId: string): WorkspaceCommand<PutAway> {
  return (dispatch, getState, { newId }) => {
    const { places } = (getState() as unknown as Placed).issues
    const closed: string[] = []
    for (const [project, { tabs }] of Object.entries(places.projects)) {
      const tab = tabs.find(
        (each) => each.kind === "chat" && each.sessionId === sessionId,
      )
      if (tab) {
        closed.push(project)
        if (isGeneral(project) && tabs.length === 1)
          dispatch(placesActions.spaceClosed({ space: project }))
        else dispatch(placesActions.tabClosed({ project, tab: tab.id, draftId: newId() }))
      } else if (tabs.some((each) => each.kind === "chats" && each.peek === sessionId))
        dispatch(placesActions.chatPeeked({ project, sessionId: null, draftId: newId() }))
    }
    const inFront = () => {
      const now = (getState() as unknown as Placed).issues.places
      return shownTab(now)?.key ?? now.shown.kind
    }
    const left = inFront()
    const reopen = () => {
      const [project] = closed
      if (project === undefined) return
      const { places: now } = (getState() as unknown as Placed).issues
      if (tabsOf(now, project).front === "chats")
        dispatch(pickChat(project, sessionId, true))
      else void dispatch(openSession({ sessionId }))
    }
    return { reopen, hasMovedOn: () => inFront() !== left }
  }
}

export function openReminded(sessionId: string): WorkspaceCommand {
  return (dispatch) => {
    dispatch(showContent({ content: "panes" }))
    void dispatch(openSession({ sessionId }))
  }
}
