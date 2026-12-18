import type { Action } from "@reduxjs/toolkit"
import { issuesActions } from "../adapters/store/issues-store"
import { tabsOf, type PlacesState } from "../adapters/store/places-slice"
import { showLead, showProject } from "../adapters/store/project-tabs-commands"
import type { WorkspaceCommand } from "../../workspace/adapters/store/commands"

type Dispatch = (action: Action | WorkspaceCommand) => unknown

const parkedPages = [
  "https://docs.nessalabs.com",
  "https://github.com/nessalabs/nessa-agent/pulls",
  "https://github.com/nessalabs/nessa_ui",
  "https://www.figma.com",
  "https://linear.app",
]

export function seedParkingMock(dispatch: Dispatch, places: () => PlacesState) {
  const project = "desktop-app"
  dispatch(showProject(project))
  dispatch(issuesActions.browserOpened({ project, url: "https://nessalabs.com" }))
  for (const url of parkedPages) {
    dispatch(issuesActions.browserOpened({ project, url }))
    dispatch(issuesActions.tabParked({ project, tab: tabsOf(places(), project).front }))
  }
  dispatch(showLead(project))
}
