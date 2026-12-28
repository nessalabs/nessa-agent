import type {
  LinkLanding,
  LinkPage,
} from "../../../workspace/adapters/store/link-commands"
import {
  canOpenBeside,
  type WorkspaceCommand,
} from "../../../workspace/adapters/store/commands"
import { isDefaultChannel } from "../../../workspace/model/gateway-id"
import { mayOpen, placeOfProject } from "../../model/space"
import { generalSpaceOf } from "../../model/general-tabs"
import { drawnConversation, selectHeldPages } from "./project-tabs-root"
import { workspaceActions } from "../../../workspace/adapters/store/slice"
import { borrowsPanes } from "../../model/project-tabs"
import { placesActions, shownTab, tabsOf, type PlacesState } from "./places-slice"

type HeldRoot = Parameters<typeof selectHeldPages>[0]

const placesIn = (state: unknown) =>
  (state as { issues: { places: PlacesState } }).issues.places

const pageFrom = ({ url, private: priv, sessionId }: LinkPage) => ({
  url,
  private: priv,
  ...(sessionId === null ? {} : { origin: sessionId }),
})

function placeForPage(
  places: PlacesState,
  project: string | null,
  newId: () => string,
): string {
  return project !== null &&
    !isDefaultChannel(project) &&
    mayOpen(project, "browser", places)
    ? project
    : generalSpaceOf(newId())
}

export function openTabFrom(
  project: string,
  page: { readonly url: string; readonly private?: boolean; readonly origin?: string },
): WorkspaceCommand {
  return (dispatch, getState, { newId }) => {
    const places = placesIn(getState())
    if (places.shown.kind !== "project" || places.shown.project !== project) {
      if (Object.hasOwn(places.projects, project) && mayOpen(project, "browser", places))
        dispatch(
          placesActions.pageAdded({
            project,
            ...page,
            private: page.private === true,
          }),
        )
      return
    }
    const place = placeForPage(places, project, newId)
    if (place !== project)
      dispatch(placesActions.projectShown({ project: place, draftId: newId() }))
    dispatch(placesActions.browserOpened({ project: place, ...page }))
  }
}

function openPageTab(page: LinkPage): WorkspaceCommand<string | null> {
  return (dispatch, getState, { newId }) => {
    const places = placesIn(getState())
    const { shown } = places
    const at =
      shown.kind === "project" || shown.kind === "page"
        ? placeOfProject(shown.project, places.appProjects)
        : null
    const project = placeForPage(places, at, newId)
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
    const places = placesIn(getState())
    const { shown } = places
    if (shown.kind !== "project" || !mayOpen(shown.project, "browser", places))
      return null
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
        !borrowsPanes(shownTab(places)?.tab) &&
        dispatch(canOpenBeside())
      )
    },
    open: openPageBeside,
  },
}
