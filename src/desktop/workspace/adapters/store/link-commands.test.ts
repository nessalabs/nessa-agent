import { expect, it } from "vitest"
import { fakeSource, settle, testStore } from "../../testing"
import { forgetSession } from "../../application/workspace-state"
import { loadWorkspace, openSession } from "./commands"
import { keepLinkPreview, panelLanding, previewLink } from "./link-commands"
import { workspaceActions } from "./slice"

async function start() {
  const store = testStore(fakeSource())
  await store.dispatch(loadWorkspace())
  await settle()
  return store
}

it("[LINKPOP-006|integration|panel-page] keeps a private link in the panel of the chat it came from and forgets it with that chat", async () => {
  const store = await start()
  store.dispatch(openSession({ sessionId: "b" }))
  store.dispatch(previewLink({ url: "https://one.test/", private: true }))
  store.dispatch(keepLinkPreview(panelLanding.open))
  const { workspace } = store.getState()
  expect(workspace.linkPreview).toBeNull()
  const id = workspace.panels.b?.tabs[0]?.id ?? ""
  expect(workspace.pageStarts).toEqual({
    [id]: { url: "https://one.test/", private: true },
  })
  expect(forgetSession(workspace, "b").pageStarts).toEqual({})
  store.dispatch(workspaceActions.panelPagePrivacy({ id, private: false }))
  expect(store.getState().workspace.pageStarts).toEqual({})
  store.dispatch(workspaceActions.panelPagePrivacy({ id, private: true }))
  expect(store.getState().workspace.pageStarts).toEqual({
    [id]: { url: "", private: true },
  })
})

it("[LINKPOP-003|integration|same-chat] keeps the chat a page belongs to when its link pops up", async () => {
  const store = await start()
  store.dispatch(openSession({ sessionId: "b" }))
  store.dispatch(previewLink({ url: "https://one.test/", sessionId: "c" }))
  expect(store.getState().workspace.linkPreview?.sessionId).toBe("c")
  store.dispatch(previewLink({ url: "https://one.test/" }))
  expect(store.getState().workspace.linkPreview?.sessionId).toBe("b")
})
