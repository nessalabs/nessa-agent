// @vitest-environment jsdom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { Provider } from "react-redux"
import { afterEach, beforeEach, expect, it, vi } from "vitest"
import {
  discardUnsent,
  loadWorkspace,
  newSession,
  sendMessage,
  setComposerText,
} from "../../adapters/store/commands"
import { paneFrame } from "../../../split-panes/testing"
import { placements as placementsOf } from "../../../split-panes/model/pane-sizing"
import { selectPanes, selectPaneSession } from "../../adapters/store/selectors"
import { ClockProvider } from "../../../../clock"
import { fakeSource, settle, testStore } from "../../testing"
import { Pane } from "./pane"

class Observer {
  observe() {}
  unobserve() {}
  disconnect() {}
}

let root: Root
let host: HTMLDivElement

beforeEach(() => {
  ;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true
  Object.assign(globalThis, { ResizeObserver: Observer, IntersectionObserver: Observer })
  Element.prototype.scrollTo ??= () => {}
  window.matchMedia ??= ((query: string) => ({
    matches: false,
    media: query,
    addEventListener() {},
    removeEventListener() {},
  })) as unknown as typeof window.matchMedia
  host = document.createElement("div")
  document.body.append(host)
  root = createRoot(host)
})

afterEach(async () => {
  await act(async () => root.unmount())
  host.remove()
})

it("shows only the home again once a refused first message is let go", async () => {
  const source = fakeSource()
  const store = testStore(source)
  await store.dispatch(loadWorkspace())
  store.dispatch(newSession())
  await settle()
  const panes = selectPanes(store.getState())
  const [placement] = panes ? placementsOf(panes.columns).panes : []
  const draftId = selectPaneSession(store.getState(), placement.key) ?? ""
  expect(store.getState().workspace.drafts[draftId]).toBeDefined()
  await act(async () =>
    root.render(
      <Provider store={store}>
        <ClockProvider now={() => 1000} elapsed={() => 1000}>
          <Pane placement={placement} frame={paneFrame(placement)} multi={false} />
        </ClockProvider>
      </Provider>,
    ),
  )
  await vi.waitFor(() =>
    expect(host.querySelector(".workspace-pane-home")).not.toBeNull(),
  )
  await act(async () => {
    store.dispatch(setComposerText({ sessionId: draftId, text: "Hey" }))
  })
  source.refuse("send", "not-supported")
  await act(async () => {
    await store.dispatch(
      sendMessage({
        initiator: "person",
        sessionId: draftId,
        selection: { draft: store.getState().workspace.composerText[draftId] },
      }),
    )
    await settle()
  })
  expect(host.querySelector(".workspace-conversation")).not.toBeNull()
  expect(host.querySelector(".workspace-pane-home")).toBeNull()
  const refused = store.getState().workspace.outbox[draftId][0]
  await act(async () => {
    store.dispatch(discardUnsent({ sessionId: draftId, messageId: refused.id }))
    await settle()
  })
  expect(host.querySelector(".workspace-pane-home")).not.toBeNull()
  expect(host.querySelector(".workspace-conversation")).toBeNull()
  expect(host.querySelectorAll("form.desktop-composer")).toHaveLength(1)
  expect(host.querySelector("article")?.getAttribute("aria-label")).toBe("New session")
  expect(host.textContent).not.toContain("Hey")
})
