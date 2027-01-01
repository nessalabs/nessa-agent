// @vitest-environment jsdom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { Provider } from "react-redux"
import { afterEach, beforeEach, expect, it, vi } from "vitest"
import { changeFeatures } from "../../../app-mode"
import { sampleDatabases } from "../../../databases/adapters/sample-databases"
import { DatabasesProvider } from "../../../databases/ui/databases-context"
import { sampleTools } from "../../../tools/adapters/sample-tools"
import { toolChoices } from "../../../tools/application/tool-choices"
import { ToolsContext } from "../../../tools/ui/tools-context"
import {
  followWorkspace,
  loadWorkspace,
  openSession,
} from "../../adapters/store/commands"
import { databaseView } from "../../model/companion"
import { fakeSource, settle, testStore } from "../../testing"
import { ChatCompanion } from "./chat-companion"

let root: Root

beforeEach(() => {
  vi.stubGlobal("IS_REACT_ACT_ENVIRONMENT", true)
  class Observer {
    observe() {}
    unobserve() {}
    disconnect() {}
  }
  vi.stubGlobal("ResizeObserver", Observer)
  root = createRoot(document.body.appendChild(document.createElement("div")))
  changeFeatures({ kind: "mode", mode: "advanced" })
})

afterEach(async () => {
  await act(async () => root.unmount())
  changeFeatures({ kind: "mode", mode: "simple" })
  document.body.replaceChildren()
  vi.unstubAllGlobals()
})

it("[PROJTOOLS-003|test|closes-an-open-page] closes a page that is open when its tool is turned off", async () => {
  const fake = fakeSource()
  const store = testStore(fake)
  await store.dispatch(loadWorkspace())
  store.dispatch(followWorkspace())
  store.dispatch(openSession({ sessionId: "a" }))
  await settle()
  const choices = toolChoices(sampleTools(), () => () => {})
  const databases = sampleDatabases()
  const asked = vi.spyOn(databases, "ask")
  await choices.at("local").read()
  await act(async () => {
    root.render(
      <Provider store={store}>
        <ToolsContext value={choices}>
          <DatabasesProvider value={databases}>
            <ChatCompanion
              sessionId="a"
              companion={{ appId: null, view: databaseView }}
              frame={{
                onClose: () => {},
                sidebarHidden: false,
                onSidebarHiddenChange: () => {},
                sideChat: undefined,
                container: null,
              }}
            />
          </DatabasesProvider>
        </ToolsContext>
      </Provider>,
    )
    await settle()
  })
  await vi.waitFor(() => expect(asked).toHaveBeenCalled())
  expect(document.body.textContent).not.toContain("Database was closed")
  await act(async () => {
    await choices.at("local").choose("database", "off")
    await settle()
  })
  await vi.waitFor(() =>
    expect(document.body.textContent).toContain("Database was closed"),
  )
})
