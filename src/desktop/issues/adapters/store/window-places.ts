import type { UnknownAction } from "@reduxjs/toolkit"
import { panesOf } from "../../../split-panes/model/pane-layout"
import type { DesktopDispatch, DesktopState } from "../../../store"
import {
  openSession,
  openTerminal,
  showContent,
} from "../../../workspace/adapters/store/commands"
import {
  itemStanding,
  openingOf,
  panesPlace,
  widgetPlace,
  type PlaceInFront,
  type WindowPlace,
} from "../../../workspace/adapters/store/window-places"
import {
  selectInActiveWorkspace,
  selectInFront,
} from "../../../workspace/adapters/store/selectors"
import { channelOf } from "../../../workspace/application/workspace-state"
import {
  paneItemKey,
  paneItemOf,
  sessionItem,
  terminalItem,
  type PaneItem,
} from "../../../workspace/model/pane-item"
import type { PlaceStanding } from "../../../workspace/model/window-trail"
import { parkedKey, parkedOf } from "../../model/parked-tabs"
import { leadTab, type ListTab, type ProjectTab } from "../../model/project-tabs"
import { hasHome, homeOf, placeOfProject, spaceOf } from "../../model/space"
import {
  placesActions,
  selectMayOpen,
  shownTab,
  tabsOf,
  type ShownTab,
} from "./places-slice"
import { leadOf } from "./project-tabs-root"
import { selectTab, showLead, showProject } from "./project-tabs-commands"

export const issuesPlace: PlaceInFront = (state) =>
  widgetPlace(state) ?? shownPlace(state)

const shownPlace: PlaceInFront = (state) => {
  const { places } = state.issues
  const { shown } = places
  switch (shown.kind) {
    case "all":
      return simplePlace("tasks", () => placesActions.allShown())
    case "projects":
      return simplePlace("projects", () => placesActions.projectsListShown())
    case "page": {
      const { project, issueId } = shown
      return simplePlace(
        `issue:${JSON.stringify([project, issueId])}`,
        () => placesActions.allPageShown({ project, issueId }),
        (at) => (channelStands(at, project) ? "away" : "gone"),
      )
    }
    case "panes":
      return loosePlace(panesPlace(state))
    case "project": {
      const front = shownTab(places)
      return front && tabPlace(front.project, front.tab, chatAtHome(state, front))
    }
  }
}

const loosePlace = (place: WindowPlace | null): WindowPlace | null =>
  place && { ...place, standing: (state) => drawnStanding(state, place.standing(state)) }

function drawnStanding(state: DesktopState, inPanes: PlaceStanding): PlaceStanding {
  return inPanes === "here" && !drawsPanes(state) ? "away" : inPanes
}

function drawsPanes({ issues: { places } }: DesktopState): boolean {
  const front = shownTab(places)
  if (front === null) return places.shown.kind === "panes"
  return front.tab === null || conversationOf(front.tab) !== null
}

function conversationStanding(
  state: DesktopState,
  project: string,
  id: string,
  conversation: PaneItem,
): PlaceStanding {
  const standing = drawnStanding(state, itemStanding(state, conversation))
  if (standing !== "here" || !isHeld(state, project, id)) return standing
  const front = conversationInFront(state)
  return front !== null && paneItemKey(front) === paneItemKey(conversation)
    ? "here"
    : "away"
}

function conversationInFront(state: DesktopState): PaneItem | null {
  const front = shownTab(state.issues.places)
  return front && (conversationOf(front.tab) ?? chatAtHome(state, front))
}

function chatAtHome(state: DesktopState, { project, tab }: ShownTab): PaneItem | null {
  if (tab !== null || homeOf(project) !== "lead") return null
  if (leadOf(state.workspace, project) !== undefined) return null
  const { panes } = state.workspace
  const drawn = panes ? panesOf(panes).map(({ item }) => item) : []
  return (
    [selectInFront(state), ...drawn]
      .map(paneItemOf)
      .find((item) => item?.kind === "session") ?? null
  )
}

function besideAtHome(
  state: DesktopState,
  project: string,
  conversation: PaneItem | null,
): boolean {
  const front = shownTab(state.issues.places)
  return (
    front?.project === project &&
    front.tab === null &&
    conversation !== null &&
    itemStanding(state, conversation) === "here"
  )
}

function conversationOf(tab: ProjectTab | null): PaneItem | null {
  if (tab?.kind === "chat") return sessionItem(tab.sessionId)
  if (tab?.kind === "terminal") return terminalItem(tab.terminalId)
  return null
}

function simplePlace(
  key: string,
  opening: () => UnknownAction,
  standing: WindowPlace["standing"] = () => "away",
): WindowPlace {
  return {
    key,
    standing,
    show: (dispatch) => {
      dispatch(showContent({ content: "panes" }))
      dispatch(opening())
    },
  }
}

function projectStands(state: DesktopState, project: string): boolean {
  const { places } = state.issues
  switch (spaceOf(project).kind) {
    case "library":
      return true
    case "general":
    case "app":
      return Object.hasOwn(places.projects, project)
    case "project":
      return (
        channelStands(state, project) &&
        placeOfProject(project, places.appProjects) === project
      )
  }
}

function channelStands(state: DesktopState, project: string): boolean {
  const channel = channelOf(state.workspace, project)
  return channel !== undefined && selectInActiveWorkspace(state, channel.gatewayId)
}

type Opening = (dispatch: DesktopDispatch) => void

function tabPlace(
  project: string,
  tab: ProjectTab | null,
  atHome: PaneItem | null,
): WindowPlace {
  const id = tab?.id ?? leadTab
  const issue = tab?.kind === "tasks" ? tab.page : null
  const conversation = atHome ?? conversationOf(tab)
  return {
    key: `tab:${JSON.stringify([project, id, issue ?? (atHome && paneItemKey(atHome))])}`,
    standing: (state) => {
      if (conversation) return conversationStanding(state, project, id, conversation)
      return projectStands(state, project) &&
        (isHeld(state, project, id) || listOpens(state, project, tab))
        ? "away"
        : "gone"
    },
    beside: (state) => id === leadTab && besideAtHome(state, project, conversation),
    show: (dispatch) => {
      dispatch(showContent({ content: "panes" }))
      dispatch((_, getState) => {
        if (tab?.kind === "tasks") return taskOpening(project, issue)(dispatch)
        const opening = heldOpening(getState(), project, id) ?? reopening(project, tab)
        opening?.(dispatch)
        if (atHome) openingOf(atHome)?.(dispatch)
      })
    },
  }
}

const isHeld = (state: DesktopState, project: string, id: string) =>
  heldOpening(state, project, id) !== null

function heldOpening(state: DesktopState, project: string, id: string): Opening | null {
  const { places } = state.issues
  if (id === leadTab)
    return hasHome(project) ? (dispatch) => dispatch(showLead(project)) : null
  const key = parkedKey(project, id)
  if (parkedOf(places.parking, key))
    return (dispatch) => {
      dispatch(showProject(project))
      dispatch(placesActions.parkedShown({ key }))
    }
  return tabsOf(places, project).tabs.some((tab) => tab.id === id)
    ? (dispatch) => dispatch(selectTab(project, id))
    : null
}

const taskOpening =
  (project: string, issueId: string | null): Opening =>
  (dispatch) =>
    void dispatch(
      issueId === null
        ? placesActions.backToList({ project })
        : placesActions.taskOpened({ project, issueId }),
    )

function listOpens(
  state: DesktopState,
  project: string,
  tab: ProjectTab | null,
): boolean {
  return (
    tab !== null &&
    (tab.kind === "tasks" || listOf(tab) !== null) &&
    selectMayOpen(state, project, tab.kind)
  )
}

function reopening(project: string, tab: ProjectTab | null): Opening | null {
  if (tab?.kind === "chat")
    return (dispatch) => void dispatch(openSession({ sessionId: tab.sessionId }))
  if (tab?.kind === "terminal")
    return (dispatch) => void dispatch(openTerminal({ terminalId: tab.terminalId }))
  const list = tab && listOf(tab)
  return list
    ? (dispatch) => void dispatch(placesActions.listReopened({ project, list }))
    : null
}

function listOf(tab: ProjectTab): ListTab | null {
  switch (tab.kind) {
    case "chats":
    case "artifacts":
    case "handoffs":
    case "history":
    case "bookmarks":
      return tab.kind
    default:
      return null
  }
}
