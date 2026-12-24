import { expect, it } from "vitest"
import { makeDesktopStore } from "../../../store"
import { createQuestionFlights } from "../../application/question-flights"
import { fakeSource, keptFilter, roomyGrid, settle, summary } from "../../testing"
import { followWorkspace, loadWorkspace } from "./commands"
import { openArtifact } from "./artifact-commands"

it("keeps an artifact open whose chat reaches the window later, and closes it when the chat leaves", async () => {
  const fake = fakeSource()
  let next = 0
  const store = makeDesktopStore({
    workspace: fake,
    now: () => 1000,
    newId: () => `id-${++next}`,
    measure: () => roomyGrid,
    overviewFilter: keptFilter(),
    questionFlights: createQuestionFlights(),
  })
  const view = () => store.getState().workspace.chatDetails.view
  await store.dispatch(loadWorkspace())
  await settle()
  store.dispatch(followWorkspace())

  store.dispatch(openArtifact({ sessionId: "late", artifactId: "a1" }))
  await settle()
  expect(view()).toMatchObject({ kind: "artifact", sessionId: "late" })

  fake.emit({ kind: "session", session: summary("late", "desktop", 500) })
  await settle()
  expect(store.getState().workspace.sessions["late"]).toBeDefined()
  expect(view()).toMatchObject({ kind: "artifact", sessionId: "late" })

  fake.emit({ kind: "session-removed", sessionId: "late", revision: 2 })
  await settle()
  expect(store.getState().workspace.sessions["late"]).toBeUndefined()
  expect(view()).toBeNull()
})
