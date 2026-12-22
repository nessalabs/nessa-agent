import type {
  LinkLanding,
  LinkPage,
} from "../../../workspace/adapters/store/link-commands"
import {
  canOpenBeside,
  type WorkspaceCommand,
} from "../../../workspace/adapters/store/commands"
import { generalSpaceOf } from "../../model/general-tabs"
import { drawnConversation, selectHeldPages } from "./project-tabs-root"
import { workspaceActions } from "../../../workspace/adapters/store/slice"
import { placesActions, shownTab, tabsOf, type PlacesState } from "./places-slice"

type HeldRoot = Parameters<typeof selectHeldPages>[0]

const placesIn = (state: unknown) =>
  (state as { issues: { places: PlacesState } }).issues.places

function openPageTab({ url, private: priv }: LinkPage): WorkspaceCommand<string | null> {
  return (dispatch, getState, { newId }) => {
    const { shown } = placesIn(getState())
    const project =
      shown.kind === "project" || shown.kind === "page"
        ? shown.project
        : generalSpaceOf(newId())
    dispatch(placesActions.projectShown({ project, draftId: newId() }))
    dispatch(placesActions.browserOpened({ project, url, private: priv }))
    return tabsOf(placesIn(getState()), project).front
  }
}

function openPageBeside({
  url,
  private: priv,
}: LinkPage): WorkspaceCommand<string | null> {
  return (dispatch, getState, { measure }) => {
    const { shown } = placesIn(getState())
    if (shown.kind !== "project") return null
    const { project } = shown
    dispatch(placesActions.pageAdded({ project, url, private: priv }))
    const pageId = tabsOf(placesIn(getState()), project).tabs.at(-1)?.id ?? ""
    dispatch(workspaceActions.openedPageBeside({ pageId, room: measure() }))
    const held = selectHeldPages(getState() as unknown as HeldRoot).has(pageId)
    if (!held) dispatch(placesActions.tabClosed({ project, tab: pageId, draftId: "" }))
    return held ? pageId : null
  }
}

export const projectLanding: LinkLanding = {
  label: "Open as a tab",
  offered: () => true,
  open: openPageTab,
  beside: {
    offered: () => (dispatch, getState) => {
      const places = placesIn(getState())
      return (
        drawnConversation(places) !== null &&
        shownTab(places)?.tab?.kind !== "chats" &&
        dispatch(canOpenBeside())
      )
    },
    open: openPageBeside,
  },
}
