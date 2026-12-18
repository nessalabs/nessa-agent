import type { Action } from "@reduxjs/toolkit"
import { issuesActions } from "../adapters/store/issues-store"
import { showLead, showProject } from "../adapters/store/project-tabs-commands"
import type { WorkspaceCommand } from "../../workspace/adapters/store/commands"

export const projectMockOn = import.meta.env.VITE_NESSA_PROJECT_MOCK === "1"

type Dispatch = (action: Action | WorkspaceCommand) => unknown

export function seedParkingMock(dispatch: Dispatch) {
  const project = "desktop-app"
  dispatch(showProject(project))
  dispatch(issuesActions.browserOpened({ project, url: "https://nessalabs.com" }))
  dispatch(issuesActions.browserOpened({ project, url: "https://docs.nessalabs.com" }))
  dispatch(issuesActions.browserOpened({ project, url: "https://github.com/nessalabs" }))
  dispatch(issuesActions.tabParked({ project, tab: "web:2" }))
  dispatch(showLead(project))
}
