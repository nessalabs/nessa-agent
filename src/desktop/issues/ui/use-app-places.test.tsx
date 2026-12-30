// @vitest-environment jsdom
import { act, type ContextType } from "react"
import { createRoot } from "react-dom/client"
import { Provider } from "react-redux"
import { expect, it } from "vitest"
import { InstalledAppsContext } from "../../installed-apps/ui/installed-apps-context"
import { loadWorkspace } from "../../workspace/adapters/store/commands"
import { fakeSource, settle, testIndex, testStore } from "../../workspace/testing"
import { useAppPlaces } from "./use-app-places"

;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true

function Places() {
  useAppPlaces(true)
  return null
}

it("[SPACE-008|unit] reads the projects again when the first read ends without an app's project", async () => {
  const own = "desktop"
  const full = testIndex()
  const lacking = {
    ...full,
    channels: full.channels.filter(({ id }) => id !== own),
    sessions: full.sessions.filter(({ channelId }) => channelId !== own),
  }
  let reads = 0
  const store = testStore({
    ...fakeSource(full),
    index: async () => (++reads === 1 ? lacking : full),
  })
  const listing = {
    kind: "ready",
    apps: [{ pluginId: "planner", keepsSessions: true, setup: { projectId: own } }],
  }
  const root = createRoot(document.createElement("div"))
  await act(async () =>
    root.render(
      <Provider store={store}>
        <InstalledAppsContext
          value={{ listing } as unknown as ContextType<typeof InstalledAppsContext>}
        >
          <Places />
        </InstalledAppsContext>
      </Provider>,
    ),
  )
  expect(reads).toBe(0)
  await act(async () => {
    await store.dispatch(loadWorkspace())
    await settle()
  })
  expect(reads).toBe(2)
  expect(store.getState().workspace.channels.map(({ id }) => id)).toContain(own)
  await act(async () => root.unmount())
})
