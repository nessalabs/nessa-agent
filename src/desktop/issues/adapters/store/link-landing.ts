import type {
  LinkLanding,
  LinkPage,
} from "../../../workspace/adapters/store/link-commands"
import {
  canOpenBeside,
  type WorkspaceCommand,
} from "../../../workspace/adapters/store/commands"
import { mayOpen } from "../../model/space"
import { generalSpaceOf } from "../../model/general-tabs"
import { drawnConversation, selectHeldPages } from "./project-tabs-root"
import { workspaceActions } from "../../../workspace/adapters/store/slice"
import { placesActions, shownTab, tabsOf, type PlacesState } from "./places-slice"

type HeldRoot = Parameters<typeof selectHeldPages>[0]

const placesIn = (state: unknown) =>
  (state as { issues: { places: PlacesState } }).issues.places

const pageFrom = ({ url, private: priv, sessionId }: LinkPage) => ({
  url,
  private: priv,
  ...(sessionId === null ? {} : { origin: sessionId }),
})

function openPageTab(page: LinkPage): WorkspaceCommand<string | null> {
  return (dispatch, getState, { newId }) => {
    const { shown, apps } = placesIn(getState())
    const project =
      (shown.kind === "project" || shown.kind === "page") &&
      mayOpen(shown.project, "browser", apps)
        ? shown.project
        : generalSpaceOf(newId())
    dispatch(placesActions.projectShown({ project, draftId: newId() }))
    dispatch(placesActions.pageAdded({ project, ...pageFrom(page) }))
    const tab = tabsOf(placesIn(getState()), project).tabs.at(-1)?.id ?? null
    if (tab !== null)
      dispatch(placesActions.tabSelected({ project, tab, draftId: newId() }))
    return tab
  }
}

export function openPageBeside(page: LinkPage): WorkspaceCommand<string | null> {
  return (dispatch, getState, { measure }) => {
    const { shown, apps } = placesIn(getState())
    if (shown.kind !== "project" || !mayOpen(shown.project, "browser", apps)) return null
    const { project } = shown
    dispatch(placesActions.pageAdded({ project, ...pageFrom(page) }))
    const pageId = tabsOf(placesIn(getState()), project).tabs.at(-1)?.id ?? ""
    dispatch(workspaceActions.openedPageBeside({ pageId, room: measure() }))
    const held = selectHeldPages(getState() as unknown as HeldRoot).has(pageId)
    if (!held) dispatch(placesActions.pageDropped({ pageId }))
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
