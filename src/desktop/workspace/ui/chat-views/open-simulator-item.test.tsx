// @vitest-environment jsdom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { Provider } from "react-redux"
import { afterEach, beforeEach, expect, it, vi } from "vitest"
import {
  SimulatorsContext,
  type SimulatorsHere,
} from "../../../simulators/ui/simulators-context"
import { sampleSimulators } from "../../../simulators/testing"
import { DropdownMenu, DropdownMenuContent, DropdownMenuTrigger } from "../../../ui/menu"
import { qualifyEntityId } from "../../model/gateway-id"
import { followWorkspace, loadWorkspace } from "../../adapters/store/commands"
import { fakeSource, summary, testStore } from "../../testing"
import { OpenSimulatorItem } from "./open-simulator-item"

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
})

afterEach(async () => {
  await act(async () => root.unmount())
  document.body.replaceChildren()
  vi.unstubAllGlobals()
})

const here: SimulatorsHere = {
  source: sampleSimulators({ after: () => {} }),
  draw: () => ({
    draw: async () => {},
    photo: async () => undefined,
    film: () => undefined,
    close: () => {},
  }),
}

async function menu(
  props: { sessionId: string; begun: boolean },
  simulators = true,
  store = testStore(fakeSource()),
) {
  await act(async () =>
    root.render(
      <Provider store={store}>
        <SimulatorsContext.Provider value={simulators ? here : undefined}>
          <DropdownMenu open>
            <DropdownMenuTrigger>More</DropdownMenuTrigger>
            <DropdownMenuContent>
              <OpenSimulatorItem {...props} />
            </DropdownMenuContent>
          </DropdownMenu>
        </SimulatorsContext.Provider>
      </Provider>,
    ),
  )
  return store
}

const item = () => document.querySelector<HTMLElement>("[data-open-simulator]")

it("[SIMVIEW-001|test|opens-from-the-menu] opens the big view of this chat's simulator", async () => {
  const store = await menu({ sessionId: "a", begun: true })
  expect(item()?.textContent).toBe("Open simulator")
  await act(async () => item()?.click())
  expect(store.getState().workspace.chatDetails.view).toMatchObject({
    kind: "companion",
    sessionId: "a",
    companion: { appId: null, view: "simulator" },
  })
})

it("[SIMVIEW-001|test|not-for-a-guest] is not there for a guest of a chat on this very server", async () => {
  const source = fakeSource()
  const store = testStore(source)
  store.dispatch(followWorkspace())
  await store.dispatch(loadWorkspace())
  await act(async () =>
    source.emit({
      kind: "session",
      session: {
        ...summary("g", "desktop", 500, "idle", { revision: 1 }),
        access: "use",
      },
    }),
  )
  expect(store.getState().workspace.guests.g?.access).toBe("use")
  await menu({ sessionId: "g", begun: true }, true, store)
  expect(item()).toBeNull()
})

it("[SIMVIEW-001|test|not-for-a-shared-chat] is not there for another person's chat, one not begun, or where nothing runs simulators", async () => {
  await menu({ sessionId: qualifyEntityId("gateway-2", "a"), begun: true })
  expect(item()).toBeNull()
  await menu({ sessionId: "a", begun: false })
  expect(item()).toBeNull()
  await menu({ sessionId: "a", begun: true }, false)
  expect(item()).toBeNull()
})
