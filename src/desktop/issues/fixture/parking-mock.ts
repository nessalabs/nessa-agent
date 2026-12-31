import type { Action } from "@reduxjs/toolkit"
import { issuesActions } from "../adapters/store/issues-store"
import { taskTabId } from "../model/project-tabs"
import type { PlacesState } from "../adapters/store/places-slice"
import { showProject } from "../adapters/store/project-tabs-commands"
import { setComposerText, type WorkspaceCommand } from "../../workspace/adapters/store/commands"
import { happen, runOf, subscribe, type Event, type Place } from "../../steady/run"

type Dispatch = (action: Action | WorkspaceCommand) => unknown

export function seedParkingMock(dispatch: Dispatch, _places: () => PlacesState) {
  const project = "desktop-app"
  const place = (new URLSearchParams(location.hash.slice(1)).get("place") ?? "ahead") as Place
  dispatch(showProject(project))
  if (place === "ahead")
    dispatch(setComposerText({ sessionId: "steps-ahead", text: "Make exports work without a connection." }))
  if (place === "task") {
    setTimeout(() => dispatch(issuesActions.newTaskAsked()), 900)
    window.addEventListener("nessa-mock-open", (event) => {
      const made = (event as CustomEvent<{ issueId: string }>).detail
      dispatch(issuesActions.taskTabOpened({ project, issueId: made.issueId }))
      dispatch(issuesActions.tabSelected({ project, tab: taskTabId(made.issueId), draftId: "steps-draft" }))
    })
  }
  window.addEventListener("message", ({ data }) => {
    if (typeof data === "string" && data.startsWith("nessa-mock:")) happen(place, data.slice(11) as Event)
  })
  const report = () => window.parent.postMessage(`nessa-phase:${place}:${runOf(place).phase}`, "*")
  subscribe(report)
  report()
}
