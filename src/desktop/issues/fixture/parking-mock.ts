import type { Action } from "@reduxjs/toolkit"
import { issuesActions } from "../adapters/store/issues-store"
import { tabsOf, type PlacesState } from "../adapters/store/places-slice"
import { parkedKey } from "../model/parked-tabs"
import { showLead, showProject } from "../adapters/store/project-tabs-commands"
import type { WorkspaceCommand } from "../../workspace/adapters/store/commands"

type Dispatch = (action: Action | WorkspaceCommand) => unknown

const parkedPages = [
  { url: "https://docs.nessalabs.com", title: "Getting started · Nessa Docs" },
  {
    url: "https://github.com/nessalabs/nessa-agent/pulls",
    title: "Pull requests · nessa-agent",
  },
  { url: "https://github.com/nessalabs/nessa_ui", title: "nessalabs/nessa_ui" },
  { url: "https://www.figma.com", title: "Desktop app · Figma" },
  { url: "https://linear.app", title: "My issues · Linear" },
]

export function seedParkingMock(dispatch: Dispatch, places: () => PlacesState) {
  const project = "desktop-app"
  dispatch(showProject(project))
  dispatch(issuesActions.browserOpened({ project, url: "https://nessalabs.com" }))
  for (const { url, title } of parkedPages) {
    dispatch(issuesActions.browserOpened({ project, url }))
    const tab = tabsOf(places(), project).front
    dispatch(issuesActions.tabParked({ project, tab }))
    dispatch(issuesActions.parkedRetitled({ key: parkedKey(project, tab), url, title }))
  }
  dispatch(showLead(project))
}
