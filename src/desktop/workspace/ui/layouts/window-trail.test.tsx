// @vitest-environment jsdom
import { act } from "react"
import { createRoot } from "react-dom/client"
import { Provider } from "react-redux"
import { afterEach, beforeEach, describe, expect, it, onTestFinished } from "vitest"
import { ClockProvider } from "../../../../clock"
import { isMac } from "../../../adapters/platform"
import { chordEvent } from "../../../model/keyboard"
import { panesOf } from "../../../split-panes/model/pane-layout"
import {
  focusPane,
  followWorkspace,
  loadWorkspace,
  newSession,
  openBeside,
  openSession,
  showContent,
} from "../../adapters/store/commands"
import { selectFocusedSessionId } from "../../adapters/store/selectors"
import { openPlace } from "../../adapters/open-place"
import { fakeSource, settle, testStore } from "../../testing"
import { PlaceContentProvider } from "../chrome/sidebar-view"
import { workspaceShortcuts } from "./shortcuts"
import { ThreeColumns } from "./three-columns"

let host: HTMLDivElement

beforeEach(() => {
  ;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true
  class Observer {
    observe() {}
    unobserve() {}
    disconnect() {}
  }
  Object.assign(globalThis, { ResizeObserver: Observer, IntersectionObserver: Observer })
  Element.prototype.scrollTo ??= () => {}
  Element.prototype.scrollIntoView ??= () => {}
  window.matchMedia ??= ((query: string) => ({
    matches: false,
    media: query,
    addEventListener() {},
    removeEventListener() {},
  })) as unknown as typeof window.matchMedia
  host = document.createElement("div")
  document.body.append(host)
})

afterEach(() => host.remove())

async function render() {
  const source = fakeSource()
  const store = testStore(source)
  await store.dispatch(loadWorkspace())
  await settle()
  const stop = store.dispatch(followWorkspace())
  onTestFinished(stop)
  store.dispatch(openSession({ sessionId: "a" }))
  const root = createRoot(host)
  await act(async () =>
    root.render(
      <Provider store={store}>
        <ClockProvider now={() => 1000} elapsed={() => 1000}>
          <PlaceContentProvider views={{ devices: <p>Your devices</p> }}>
            <ThreeColumns hostKind="browser" browserSurface />
          </PlaceContentProvider>
        </ClockProvider>
      </Provider>,
    ),
  )
  const run = (step: () => unknown) =>
    act(async () => {
      step()
      await settle()
    })
  const open = (sessionId: string) =>
    run(() => store.dispatch(openSession({ sessionId })))
  const front = () => selectFocusedSessionId(store.getState())
  return { store, source, root, run, open, front }
}

const button = (label: string) =>
  host.querySelector<HTMLButtonElement>(
    `.workspace-titlebar-navigation button[aria-label^="${label}"]`,
  )
const click = (label: string) => act(async () => button(label)?.click())
const enabled = () => [!button("Go back")?.disabled, !button("Go forward")?.disabled]
const press = (command: string, target: EventTarget = window) =>
  act(async () => {
    const binding = workspaceShortcuts.find((each) => each.command === command)
    if (!binding) throw new Error(`no ${command}`)
    target.dispatchEvent(
      new KeyboardEvent("keydown", {
        ...chordEvent(binding.chord, isMac),
        bubbles: true,
        cancelable: true,
      }),
    )
  })
const page = () => host.querySelector(".place-view")?.getAttribute("aria-label") ?? null

describe("back and forward beside the sidebar button", () => {
  it("[WINDOWTRAIL-005|test|buttons-and-keys] goes back and forward between chats with the buttons and with the keys", async () => {
    const { root, open, front } = await render()
    expect(enabled()).toEqual([false, false])
    await open("b")
    await open("c")
    await click("Go back")
    expect(front()).toBe("b")
    await press("goBack")
    expect(front()).toBe("a")
    expect(enabled()).toEqual([false, true])
    await press("goBack")
    expect(front()).toBe("a")
    await press("goForward")
    expect(front()).toBe("b")
    await open("d")
    expect(enabled()).toEqual([true, false])
    await act(async () => root.unmount())
  })

  it("[WINDOWTRAIL-005|test|over-a-page] leaves a page for the chat before it, and returns to the page", async () => {
    const { root, run, open, front } = await render()
    await open("b")
    await run(() => openPlace("devices"))
    expect(page()).toBe("Devices")
    await click("Go back")
    expect([page(), front()]).toEqual([null, "b"])
    await press("goForward")
    expect(page()).toBe("Devices")
    await press("goBack")
    await press("goBack")
    expect([page(), front()]).toEqual([null, "a"])
    await act(async () => root.unmount())
  })

  it("[WINDOWTRAIL-005|test|under-a-dialog] moves nothing with the keys while a dialog covers the window", async () => {
    const { root, open, front } = await render()
    await open("b")
    await press("switcher")
    await press("goBack")
    expect(front()).toBe("b")
    await press("switcher")
    const dialog = document.createElement("div")
    dialog.setAttribute("aria-modal", "true")
    document.body.append(dialog)
    await press("goBack")
    expect(front()).toBe("b")
    dialog.remove()
    await press("goBack")
    expect(front()).toBe("a")
    await act(async () => root.unmount())
  })

  it("[WINDOWTRAIL-001|test|every-agent] counts the view of every agent as a place", async () => {
    const { store, root, run, front } = await render()
    await run(() => store.dispatch(showContent({ content: "agents" })))
    await click("Go back")
    expect([store.getState().workspace.content, front()]).toEqual(["panes", "a"])
    await click("Go forward")
    expect(store.getState().workspace.content).toBe("agents")
    await act(async () => root.unmount())
  })

  it("[WINDOWTRAIL-002|test|deleted-chat] skips a deleted chat and a new chat that was left empty", async () => {
    const { store, source, root, run, open, front } = await render()
    await open("b")
    await run(() => store.dispatch(newSession()))
    await open("c")
    await run(() =>
      source.emit({ kind: "session-removed", sessionId: "b", revision: 900 }),
    )
    await click("Go back")
    expect(front()).toBe("a")
    await act(async () => root.unmount())
  })

  it("[WINDOWTRAIL-001|test|split-is-one-step] keeps a split as one step, however often the panes take turns", async () => {
    const { store, root, run, open, front } = await render()
    await open("b")
    await run(() => store.dispatch(openBeside({ sessionId: "c" })))
    const panes = store.getState().workspace.panes
    const keys = panes ? panesOf(panes).map((pane) => pane.key) : []
    expect(keys).toHaveLength(2)
    for (const pane of [...keys, ...keys])
      await run(() => store.dispatch(focusPane({ pane })))
    await click("Go back")
    expect(front()).toBe("a")
    await act(async () => root.unmount())
  })

  it("[WINDOWTRAIL-005|test|in-a-terminal] leaves the keys to a terminal that reads Control", async () => {
    const { root, open, front } = await render()
    await open("b")
    const terminal = document.createElement("div")
    terminal.dataset.slot = "terminal"
    const input = terminal.appendChild(document.createElement("textarea"))
    document.body.append(terminal)
    input.focus()
    await press("goBack", input)
    expect(front()).toBe(isMac ? "a" : "b")
    terminal.remove()
    await act(async () => root.unmount())
  })
})
