// @vitest-environment jsdom
import { act } from "react"
import { createRoot } from "react-dom/client"
import { Provider } from "react-redux"
import { expect, it } from "vitest"
import { loadWorkspace } from "../../workspace/adapters/store/commands"
import { workspaceActions } from "../../workspace/adapters/store/slice"
import {
  fakeSource,
  settle,
  shownIn,
  testIndex,
  testStore,
} from "../../workspace/testing"
import {
  openArtifactTab,
  showArtifactChat,
  showProject,
} from "../adapters/store/project-tabs-commands"
import { placesActions, tabsOf } from "../adapters/store/places-slice"
import { librarySpace } from "../model/space"
import { usePagesInProjects } from "./pages-in-projects"

;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true

const project = "desktop"

function Window({ projects }: { projects: boolean }) {
  usePagesInProjects(projects)
  return null
}

it("[TABSPLIT-002|unit|other-arrangement] leaves pages out of the three-pane view and keeps the project's split", async () => {
  const store = testStore(fakeSource(testIndex()))
  await store.dispatch(loadWorkspace())
  await settle()
  store.dispatch(showProject(project))
  store.dispatch(placesActions.browserOpened({ project, url: "https://one.test/" }))
  const page = tabsOf(store.getState().issues.places, project).front
  store.dispatch(
    workspaceActions.openedBeside({
      sessionId: "b",
      room: { width: 1400, height: 900, spare: 240 },
    }),
  )
  const split = [`page ${page}`, "b"]
  const shown = () => shownIn(store.getState().workspace.panes)
  const root = createRoot(document.createElement("div"))
  const draw = (projects: boolean) =>
    act(async () =>
      root.render(
        <Provider store={store}>
          <Window projects={projects} />
        </Provider>,
      ),
    )
  await draw(true)
  expect(shown()).toEqual(split)
  await draw(false)
  expect(shown()).toEqual(["b"])
  await draw(true)
  store.dispatch(showProject(project))
  expect(shown()).toEqual(split)
  await act(async () => root.unmount())
})

it("[LIBTAB-012|unit|other-arrangement] lets the other arrangements split a chat that stood beside an artifact", async () => {
  const store = testStore(fakeSource(testIndex()))
  await store.dispatch(loadWorkspace())
  await settle()
  store.dispatch(
    openArtifactTab(librarySpace, {
      gatewayId: "local",
      sessionId: "a",
      file: {
        kind: "file",
        artifactId: "plan",
        version: 1,
        name: "plan.md",
        digest: "d",
        mediaType: "text/markdown",
        size: 1,
      },
    }),
  )
  const tab = tabsOf(store.getState().issues.places, librarySpace).front
  store.dispatch(showArtifactChat(librarySpace, tab))
  expect(shownIn(store.getState().workspace.panes)).toEqual(["a"])
  const root = createRoot(document.createElement("div"))
  await act(async () =>
    root.render(
      <Provider store={store}>
        <Window projects={false} />
      </Provider>,
    ),
  )
  store.dispatch(
    workspaceActions.openedBeside({
      sessionId: "b",
      room: { width: 1400, height: 900, spare: 240 },
    }),
  )
  expect(shownIn(store.getState().workspace.panes)).toEqual(["a", "b"])
  await act(async () => root.unmount())
})
