// @vitest-environment jsdom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { Provider } from "react-redux"
import { afterEach, beforeEach, expect, it } from "vitest"
import {
  followWorkspace,
  loadWorkspace,
  openSession,
  startSideChat,
} from "../../adapters/store/commands"
import { selectPanes } from "../../adapters/store/selectors"
import { ClockProvider } from "../../../../clock"
import { placements } from "../../../split-panes/model/pane-sizing"
import { paneFrame } from "../../../split-panes/testing"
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

async function shown() {
  const source = fakeSource()
  const store = testStore(source)
  await store.dispatch(loadWorkspace())
  store.dispatch(followWorkspace())
  store.dispatch(openSession({ sessionId: "a" }))
  await settle()
  const panes = selectPanes(store.getState())
  if (!panes) throw new Error("the chat has no pane")
  await act(async () => {
    root.render(
      <Provider store={store}>
        <ClockProvider now={() => 1000} elapsed={() => 1000}>
          {placements(panes.columns).panes.map((placement) => (
            <Pane
              key={placement.key}
              placement={placement}
              frame={paneFrame(placement)}
              multi={false}
            />
          ))}
        </ClockProvider>
      </Provider>,
    )
  })
  await act(async () => new Promise((resolve) => setTimeout(resolve, 50)))
  await act(async () => {
    await store.dispatch(startSideChat({ sessionId: "a", initiator: "person" }))
    await settle()
  })
  return { source }
}

const sideChat = () => host.querySelector('section[aria-label="Side chat"]')
const closeButton = () => {
  const button = sideChat()?.querySelector<HTMLButtonElement>(
    '[aria-label="Close side chat"]',
  )
  if (!button) throw new Error("no side chat is shown")
  return button
}
const close = () =>
  act(async () => {
    closeButton().click()
    await settle()
  })

it("SIDECHAT-001: shows the side chat inside its chat's pane and closing it deletes it", async () => {
  const { source } = await shown()
  expect(sideChat()?.closest("article")?.querySelectorAll("textarea")).toHaveLength(2)
  await close()
  expect(source.calls).toContainEqual(["delete", "a-side", "person"])
  expect(sideChat()).toBeNull()
})

it("SIDECHAT-001: a close that is refused keeps the side chat, says so and can be asked again", async () => {
  const { source } = await shown()
  source.refuse("delete", "unavailable")
  await close()
  expect(sideChat()?.textContent).toContain("The side chat didn’t close. Try again.")
  expect(closeButton().disabled).toBe(false)
  source.refuse("delete", undefined)
  await close()
  expect(sideChat()).toBeNull()
})
