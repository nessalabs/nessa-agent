import type { WorkspaceCommand } from "../../../workspace/adapters/store/commands"
import type { ArrivingTab } from "../../model/project-tabs"
import { appSpaceOf, type AppOpening } from "../../model/space"
import { placesActions, shownTab, type PlacesState } from "./places-slice"

export interface AppTabAsked {
  readonly appId: string
  readonly tab:
    | { readonly kind: "page"; readonly url: string }
    | { readonly kind: "chat"; readonly conversationId: string }
  readonly opens: readonly ("page" | "chat")[]
  readonly inView: "home" | "pane" | null
}

const openingOf: Readonly<Record<"page" | "chat", AppOpening>> = {
  page: "browser",
  chat: "chat",
}

const placesIn = (state: unknown) =>
  (state as { issues: { places: PlacesState } }).issues.places

export function openAppTab(asked: AppTabAsked): WorkspaceCommand<boolean> {
  return (dispatch, getState, { newId }) => {
    const { workspace } = getState()
    let tab: ArrivingTab
    if (asked.tab.kind === "page") tab = asked.tab
    else {
      const sessionId = asked.tab.conversationId
      if (!Object.hasOwn(workspace.sessions, sessionId)) return false
      tab = { kind: "chat", sessionId }
    }
    const shown = shownTab(placesIn(getState()))
    const homeShown =
      shown !== null && shown.project === appSpaceOf(asked.appId) && shown.tab === null
    dispatch(
      placesActions.appTabOpened({
        appId: asked.appId,
        opens: asked.opens.map((kind) => openingOf[kind]),
        tab,
        front: asked.inView === "pane" || (asked.inView === "home" && homeShown),
        draftId: newId(),
      }),
    )
    return true
  }
}
