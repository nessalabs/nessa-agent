// @vitest-environment jsdom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { Provider } from "react-redux"
import { afterEach, beforeEach, expect, it } from "vitest"
import { ClockProvider } from "../../../../clock"
import {
  createWidgetRegistry,
  WidgetRegistryProvider,
  type WidgetPlugin,
} from "../../../widgets"
import {
  closeView,
  followWorkspace,
  loadWorkspace,
  openSession,
  openView,
  setViewSideChat,
  toggleChatDetails,
} from "../../adapters/store/commands"
import {
  controlledAnimationFrames,
  fakeSource,
  flushAnimationFrames,
  settle,
  summary,
  testStore,
  type AnimationFrames,
} from "../../testing"
import { DecisionAnswersProvider } from "../decisions/decision-answers"
import { ThreeColumns } from "../layouts/three-columns"

let host: HTMLDivElement
let root: Root
let animation: AnimationFrames

beforeEach(() => {
  ;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true
  animation = controlledAnimationFrames()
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
  root = createRoot(host)
})

afterEach(async () => {
  await act(async () => root.unmount())
  host.remove()
  animation.restore()
})

const frames = () => flushAnimationFrames(animation, act)

async function render() {
  const fake = fakeSource()
  const store = testStore(fake)
  await store.dispatch(loadWorkspace())
  await settle()
  store.dispatch(followWorkspace())
  store.dispatch(openSession({ sessionId: "a" }))
  await settle()
  await act(async () =>
    root.render(
      <Provider store={store}>
        <WidgetRegistryProvider registry={createWidgetRegistry<WidgetPlugin>([])}>
          <ClockProvider now={() => 0} elapsed={() => 0}>
            <DecisionAnswersProvider>
              <ThreeColumns hostKind="browser" browserSurface />
            </DecisionAnswersProvider>
          </ClockProvider>
        </WidgetRegistryProvider>
      </Provider>,
    ),
  )
  await frames()
  return { store, fake }
}

const view = () => document.querySelector('[data-slot="focus-view"]')
const sideChat = () => document.querySelector("[data-chat-views-side]")
const paneField = () =>
  host.querySelector<HTMLTextAreaElement>(".workspace-pane textarea")
const sideField = () => sideChat()?.querySelector<HTMLTextAreaElement>("textarea") ?? null

it("shows the chat beside a view with one draft, one read and focus kept in the view", async () => {
  const { store, fake } = await render()
  const reads = () =>
    fake.calls.filter(([method, id]) => method === "transcript" && id === "a")
  const readsBefore = reads().length
  await act(
    async () => void store.dispatch(openView({ kind: "decisions", sessionId: "a" })),
  )
  await frames()
  expect(view()).not.toBeNull()
  expect(sideChat()).toBeNull()
  await act(async () => void store.dispatch(setViewSideChat({ shown: true })))
  await settle()
  await frames()
  expect(sideField()).not.toBeNull()
  expect(paneField()).not.toBeNull()
  const field = sideField() as HTMLTextAreaElement
  await act(async () => {
    const setter = Object.getOwnPropertyDescriptor(
      HTMLTextAreaElement.prototype,
      "value",
    )?.set
    setter?.call(field, "from the side")
    field.dispatchEvent(new Event("input", { bubbles: true }))
  })
  await frames()
  expect(store.getState().workspace.composerText.a?.text).toBe("from the side")
  expect(paneField()?.value).toBe("from the side")
  expect(reads().length).toBe(readsBefore)
  expect(view()?.contains(document.activeElement)).toBe(true)
  await act(async () => void store.dispatch(setViewSideChat({ shown: false })))
  await frames()
  expect(sideChat()).toBeNull()
  expect(paneField()?.value).toBe("from the side")
})

it("[DOCAWAY-001|test|opened-while-away] offers no chat beside a document whose chat isn't listed", async () => {
  const { store } = await render()
  const artifact = { kind: "artifact", gatewayId: "local", artifactId: "trip" } as const
  await act(async () => void store.dispatch(openView({ ...artifact, sessionId: "a" })))
  await frames()
  expect(sideChat()).not.toBeNull()
  await act(
    async () => void store.dispatch(openView({ ...artifact, sessionId: "home~away" })),
  )
  await frames()
  expect(view()).not.toBeNull()
  expect(sideChat()).toBeNull()
  expect(view()?.querySelector("[data-side-chat]")).toBeNull()
})

it("shows an artifact without a chat beside it until its chat reaches the window", async () => {
  const { store, fake } = await render()
  await act(
    async () =>
      void store.dispatch(
        openView({
          kind: "artifact",
          sessionId: "late",
          gatewayId: "local",
          artifactId: "a1",
        }),
      ),
  )
  await settle()
  await frames()
  expect(view()).not.toBeNull()
  expect(view()?.getAttribute("data-side-chat")).toBeNull()
  expect(sideField()).toBeNull()
  await act(
    async () =>
      void fake.emit({ kind: "session", session: summary("late", "desktop", 500) }),
  )
  await settle()
  await frames()
  expect(view()).not.toBeNull()
  expect(sideField()).not.toBeNull()
})

it("closes the card when a view opens, and pauses the window's keys until it closes", async () => {
  const { store } = await render()
  const pane = store.getState().workspace.panes?.focused
  await act(async () => void store.dispatch(toggleChatDetails({ pane, instant: true })))
  await frames()
  expect(host.querySelector('[data-chat-details-card][data-state="open"]')).not.toBeNull()
  await act(
    async () => void store.dispatch(openView({ kind: "decisions", sessionId: "a" })),
  )
  await frames()
  expect(store.getState().workspace.chatDetails.card).toBeNull()
  const sidebarBefore = store.getState().workspace.chrome.sidebar.open
  await act(async () =>
    window.dispatchEvent(
      new KeyboardEvent("keydown", {
        code: "KeyB",
        key: "b",
        metaKey: true,
        ctrlKey: true,
        bubbles: true,
      }),
    ),
  )
  expect(store.getState().workspace.chrome.sidebar.open).toBe(sidebarBefore)
  await act(async () => void store.dispatch(closeView()))
  await frames()
  expect(view()).toBeNull()
})
