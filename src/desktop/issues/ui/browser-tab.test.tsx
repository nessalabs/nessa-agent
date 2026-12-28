// @vitest-environment jsdom
import { act } from "react"
import { createRoot } from "react-dom/client"
import { Provider } from "react-redux"
import { expect, it, vi } from "vitest"
import type { BrowserLocation } from "../../browser/browser-view"
import { loadWorkspace } from "../../workspace/adapters/store/commands"
import { fakeSource, settle, testIndex, testStore } from "../../workspace/testing"
import { issuesActions } from "../adapters/store/issues-store"
import { tabsOf } from "../adapters/store/places-slice"
import { chooseInNewTab } from "../adapters/store/project-tabs-commands"
import { generalSpaceOf } from "../model/general-tabs"
import { BrowserTab } from "./browser-tab"

const { seen } = vi.hoisted(() => ({
  seen: { tell: (_: BrowserLocation) => {} },
}))
vi.mock("../../model/project-mock", () => ({ projectMockOn: false }))
vi.mock("../../browser/browser-view", () => ({
  BrowserView: ({
    onLocationChange,
  }: {
    onLocationChange: (at: BrowserLocation) => void
  }) => {
    seen.tell = onLocationChange
    return null
  },
}))

it("[BROWSERMARK-009] keeps the cloud address its page reports, and drops it as the page leaves", async () => {
  vi.stubGlobal("IS_REACT_ACT_ENVIRONMENT", true)
  const space = generalSpaceOf("one")
  const store = testStore(fakeSource(testIndex()))
  await store.dispatch(loadWorkspace())
  await settle()
  store.dispatch(issuesActions.newTabAdded({ project: space }))
  const front = () => {
    const tabs = tabsOf(store.getState().issues.places, space)
    const tab = tabs.tabs.find((each) => each.id === tabs.front)
    if (tab?.kind !== "browser") throw new Error("no page in front")
    return tab
  }
  store.dispatch(
    chooseInNewTab(space, tabsOf(store.getState().issues.places, space).front, {
      kind: "browser",
      url: "http://localhost:3000/",
    }),
  )
  const root = createRoot(document.createElement("div"))
  await act(async () =>
    root.render(
      <Provider store={store}>
        <BrowserTab
          project={space}
          tab={front()}
          ownTab
          onFavicon={() => {}}
          onPage={() => {}}
          controlRef={() => {}}
        />
      </Provider>,
    ),
  )
  const cloud = "http://localhost:3000/"
  await act(async () =>
    seen.tell({ url: "http://127.0.0.1:61721/", favicon: null, parked: true, cloud }),
  )
  expect(front()).toMatchObject({ url: "http://127.0.0.1:61721/", cloud })
  await act(async () => seen.tell({ url: "https://docs.test/", favicon: null }))
  expect(front()).not.toHaveProperty("cloud")
  await act(async () => root.unmount())
  vi.unstubAllGlobals()
})
