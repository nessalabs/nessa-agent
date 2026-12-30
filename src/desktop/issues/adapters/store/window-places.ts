import type { UnknownAction } from "@reduxjs/toolkit"
import type { DesktopDispatch, DesktopState } from "../../../store"
import {
  openSession,
  openTerminal,
  showContent,
} from "../../../workspace/adapters/store/commands"
import {
  chatOpens,
  panesPlace,
  terminalOpens,
  type PlaceInFront,
  type WindowPlace,
} from "../../../workspace/adapters/store/window-places"
import { selectInActiveWorkspace } from "../../../workspace/adapters/store/selectors"
import { channelOf } from "../../../workspace/application/workspace-state"
import { parkedKey, parkedOf } from "../../model/parked-tabs"
import { leadTab, type ListTab, type ProjectTab } from "../../model/project-tabs"
import { placeOfProject, spaceOf } from "../../model/space"
import { placesActions, selectMayOpen, shownTab, tabsOf } from "./places-slice"
import { selectTab, showLead, showProject } from "./project-tabs-commands"

export const issuesPlace: PlaceInFront = (state) => {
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
      return front && tabPlace(front.project, front.tab)
    }
  }
}

function loosePlace(place: WindowPlace | null): WindowPlace | null {
  return (
    place && {
      ...place,
      standing: (state) => {
        const standing = place.standing(state)
        const behind = state.issues.places.shown.kind !== "panes"
        return standing === "here" && behind ? "away" : standing
      },
    }
  )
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

function tabPlace(project: string, tab: ProjectTab | null): WindowPlace {
  const id = tab?.id ?? leadTab
  const issue = tab?.kind === "tasks" ? tab.page : null
  return {
    key: `tab:${JSON.stringify([project, id, issue])}`,
    standing: (state) =>
      conversationOpens(state, tab) ||
      (projectStands(state, project) &&
        (isHeld(state, project, id) || listOpens(state, project, tab)))
        ? "away"
        : "gone",
    show: (dispatch) => {
      dispatch(showContent({ content: "panes" }))
      dispatch((_, getState) => {
        if (tab?.kind === "tasks") return taskOpening(project, issue)(dispatch)
        const opening = heldOpening(getState(), project, id) ?? reopening(project, tab)
        opening?.(dispatch)
      })
    },
  }
}

const isHeld = (state: DesktopState, project: string, id: string) =>
  heldOpening(state, project, id) !== null

function heldOpening(state: DesktopState, project: string, id: string): Opening | null {
  const { places } = state.issues
  if (id === leadTab) return (dispatch) => dispatch(showLead(project))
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

function conversationOpens(state: DesktopState, tab: ProjectTab | null): boolean {
  if (tab?.kind === "chat") return chatOpens(state, tab.sessionId)
  return tab?.kind === "terminal" && terminalOpens(state, tab.terminalId)
}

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
