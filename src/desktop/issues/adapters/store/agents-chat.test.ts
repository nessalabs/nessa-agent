import { describe, expect, it } from "vitest"
import { makeDesktopStore } from "../../../store"
import { createQuestionFlights } from "../../../workspace/application/question-flights"
import { fakeSource, keptFilter, roomyGrid, settle } from "../../../workspace/testing"
import { loadWorkspace } from "../../../workspace/adapters/store/commands"
import { workspaceActions } from "../../../workspace/adapters/store/slice"
import { selectInFront } from "../../../workspace/adapters/store/selectors"
import type { WorkspaceDependencies } from "../../../workspace"
import { issuesActions } from "./issues-store"

async function loaded() {
  let next = 0
  const store = makeDesktopStore({
    workspace: fakeSource(),
    now: () => 1000,
    newId: () => `id-${++next}`,
    measure: () => roomyGrid,
    overviewFilter: keptFilter(),
    questionFlights: createQuestionFlights(),
    channels: {} as WorkspaceDependencies["channels"],
  })
  await store.dispatch(loadWorkspace())
  await settle()
  store.dispatch(issuesActions.shown({ kind: "agents", filter: "all" }))
  return store
}

describe("the narrow Agents chat step", () => {
  it("follows whatever comes in front, a new project's coordinator included", async () => {
    const store = await loaded()
    expect(store.getState().issues.places.agentsChat).toBe(false)
    const opening = "o1"
    store.dispatch(
      workspaceActions.channelCreationOpened({
        opening,
        model: { provider: "anthropic", modelId: "m" },
      }),
    )
    const before = selectInFront(store.getState())
    store.dispatch(
      workspaceActions.channelMade({
        opening,
        channel: {
          id: "made",
          name: "made",
          sectionId: "s",
          private: false,
          topic: "",
          coordinatorConversationId: "made-coordinator",
        },
        draftId: "made-coordinator",
      }),
    )
    expect(selectInFront(store.getState())).not.toBe(before)
    expect(store.getState().issues.places.agentsChat).toBe(true)
  })

  it("goes back to the list when a pane closes, though a fresh draft comes in front", async () => {
    const store = await loaded()
    store.dispatch(workspaceActions.draftCreated({ draftId: "d1" }))
    expect(store.getState().issues.places.agentsChat).toBe(true)
    const pane = store.getState().workspace.panes?.focused as number
    store.dispatch(workspaceActions.paneClosed({ pane, draftId: "d2" }))
    expect(store.getState().issues.places.agentsChat).toBe(false)
    store.dispatch(workspaceActions.draftCreated({ draftId: "d3" }))
    store.dispatch(issuesActions.agentsBack())
    expect(store.getState().issues.places.agentsChat).toBe(false)
  })

  it("stays on the list while nothing new comes in front", async () => {
    const store = await loaded()
    store.dispatch(workspaceActions.gatewaysUpdated({ gateways: [] }))
    expect(store.getState().issues.places.agentsChat).toBe(false)
  })
})
