import { expect, it } from "vitest"
import { makeDesktopStore } from "../../../store"
import { createQuestionFlights } from "../../application/question-flights"
import {
  fakeSource,
  keptFilter,
  roomyGrid,
  settle,
  summary,
  silentChatActs,
} from "../../testing"
import { followWorkspace, loadWorkspace, openView } from "./commands"
import { openArtifact } from "./artifact-commands"

async function opened() {
  const fake = fakeSource()
  let next = 0
  const store = makeDesktopStore({
    workspace: fake,
    now: () => 1000,
    newId: () => `id-${++next}`,
    measure: () => roomyGrid,
    overviewFilter: keptFilter(),
    questionFlights: createQuestionFlights(),
    chatActs: silentChatActs,
  })
  await store.dispatch(loadWorkspace())
  await settle()
  store.dispatch(followWorkspace())
  store.dispatch(openArtifact({ sessionId: "late", artifactId: "a1" }))
  await settle()
  const view = () => store.getState().workspace.chatDetails.view
  expect(view()).toMatchObject({ kind: "artifact", sessionId: "late" })
  return { fake, store, view }
}

it("keeps an artifact open whose chat reaches the window later, and closes it when the chat leaves", async () => {
  const { fake, store, view } = await opened()

  fake.emit({ kind: "session", session: summary("late", "desktop", 500) })
  await settle()
  expect(store.getState().workspace.sessions["late"]).toBeDefined()
  expect(view()).toMatchObject({ kind: "artifact", sessionId: "late" })

  fake.emit({ kind: "session-removed", sessionId: "late", revision: 2 })
  await settle()
  expect(store.getState().workspace.sessions["late"]).toBeUndefined()
  expect(view()).toBeNull()
})

it("closes an artifact whose chat is removed before it reaches the window, and opens it again when asked", async () => {
  const { fake, store, view } = await opened()

  fake.emit({ kind: "session-removed", sessionId: "late", revision: 2 })
  await settle()
  expect(view()).toBeNull()

  store.dispatch(openArtifact({ sessionId: "late", artifactId: "a1" }))
  await settle()
  expect(view()).toMatchObject({ kind: "artifact", sessionId: "late" })
})

it("opens no other view of a chat the window does not hold", async () => {
  const { store, view } = await opened()

  store.dispatch(openView({ kind: "outputs", sessionId: "late" }))
  expect(view()).toBeNull()
})
