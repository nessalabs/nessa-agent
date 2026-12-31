import type { Action } from "@reduxjs/toolkit"
import { issuesActions } from "../adapters/store/issues-store"
import { chatTabId, taskTabId } from "../model/project-tabs"
import { placesActions, type PlacesState } from "../adapters/store/places-slice"
import { showProject } from "../adapters/store/project-tabs-commands"
import {
  setComposerText,
  type WorkspaceCommand,
} from "../../workspace/adapters/store/commands"
import {
  choose,
  happen,
  offerModels,
  onOpening,
  runOf,
  subscribe,
  type Event,
  type Place,
} from "../../steady/run"

type Dispatch = (action: Action | WorkspaceCommand) => unknown

export function seedParkingMock(dispatch: Dispatch, places: () => PlacesState) {
  offerModels([
    { id: "deep", name: "Fable 5.2", chat: true },
    { id: "strong", name: "Opus 5.6", chat: true },
    { id: "quick", name: "Sonnet 5.6", chat: true },
    { id: "small", name: "Haiku 5.5", chat: true },
    { id: "outside", name: "GPT-6.3 Astra", chat: false },
    { id: "outside-quick", name: "GPT-6.2 Sol", chat: false },
  ])
  const project = "desktop-app"
  const asked = new URLSearchParams(location.hash.slice(1)).get("place") ?? "ahead"
  const place: Place = asked === "task" ? "task" : "ahead"
  const openChat = (sessionId: string) => {
    dispatch(placesActions.newTabAdded({ project }))
    const tab = places().projects[project]?.front ?? ""
    dispatch(
      placesActions.newTabChosen({
        project,
        tab,
        choice: { kind: "chat", sessionId },
        draftId: `draft-${sessionId}`,
      }),
    )
    dispatch(
      placesActions.tabSelected({
        project,
        tab: chatTabId(sessionId),
        draftId: `draft-${sessionId}`,
      }),
    )
  }
  dispatch(showProject(project))
  if (asked === "ahead")
    dispatch(
      setComposerText({
        sessionId: "steps-ahead",
        text: "Make exports work without a connection.",
      }),
    )
  if (place === "task") {
    setTimeout(() => dispatch(issuesActions.newTaskAsked()), 900)
    onOpening((made) => {
      if (made.kind !== "task") return
      dispatch(issuesActions.taskTabOpened({ project, issueId: made.issueId }))
      dispatch(
        issuesActions.tabSelected({
          project,
          tab: taskTabId(made.issueId),
          draftId: "steps-draft",
        }),
      )
      if (made.chat) openChat("steps-task")
    })
  }
  onOpening((asked) => {
    if (asked.kind !== "flow") return
    const { phase } = runOf("ahead")
    if (phase === "draft" || phase === "done") choose("ahead", asked.name)
    openChat("steps-ahead")
    dispatch(
      setComposerText({
        sessionId: "steps-ahead",
        text: "Make exports work without a connection.",
      }),
    )
  })
  window.addEventListener("message", ({ data }) => {
    if (typeof data === "string" && data.startsWith("nessa-mock:"))
      happen(place, data.slice(11) as Event)
  })
  const report = () =>
    window.parent.postMessage(`nessa-phase:${asked}:${runOf(place).phase}`, "*")
  subscribe(report)
  report()
}
