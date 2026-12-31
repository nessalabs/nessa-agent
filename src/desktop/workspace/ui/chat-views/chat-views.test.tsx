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
import {
  SimulatorsContext,
  type SimulatorsHere,
} from "../../../simulators/ui/simulators-context"
import { sampleSimulators } from "../../../simulators/testing"
import { AppContent, type ShownApp } from "../app-content"
import type { Companion } from "../../model/companion"
import { emptyTranscript } from "../../model/transcript"
import { previewLink } from "../../adapters/store/link-commands"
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

const shownApps: ShownApp[] = []
const drawApp = (shown: ShownApp) => {
  shownApps.push(shown)
  return <p data-drawn-app={shown.view} />
}

async function render(simulators?: SimulatorsHere) {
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
              <AppContent.Provider value={drawApp}>
                <SimulatorsContext.Provider value={simulators}>
                  <ThreeColumns hostKind="browser" browserSurface />
                </SimulatorsContext.Provider>
              </AppContent.Provider>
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

const phone: Companion = {
  appId: "phones",
  view: "phone",
  at: "udid-1",
  title: "iPhone 17e",
  status: "Running",
}
const tablet: Companion = { ...phone, view: "tablet", title: "iPad", status: "Stopped" }
const companionButton = () =>
  host.querySelector<HTMLButtonElement>('[data-companion="phones/phone"]')
const companionRows = async () => {
  const list = host.querySelector<HTMLButtonElement>("[data-companions]")
  await act(async () => {
    list?.focus()
    list?.dispatchEvent(new PointerEvent("pointerdown", { bubbles: true, button: 0 }))
  })
  await settle()
  await frames()
  return [...document.querySelectorAll<HTMLElement>('[role="menuitem"][data-companion]')]
}

it("[COMPANION-006|test|several-listed] lists what stands beside a chat behind one button when there is more than one", async () => {
  const { fake } = await render()
  const transcript = {
    ...emptyTranscript("a"),
    companions: [phone, tablet],
    revision: 1001,
  }
  await act(async () => fake.emit({ kind: "transcript", transcript }))
  await frames()
  expect(companionButton()).toBeNull()
  const list = host.querySelectorAll("[data-companions]")
  expect([...list].map((each) => each.getAttribute("aria-label"))).toEqual([
    "2 open beside this chat",
  ])
  const rows = await companionRows()
  expect(rows.map((row) => row.dataset.companion)).toEqual([
    "phones/phone",
    "phones/tablet",
  ])
  expect(rows[1]?.textContent).toContain("iPad")
  expect(rows[1]?.textContent).toContain("Stopped")
  await act(async () => rows[1]?.click())
  await settle()
  await frames()
  expect(view()?.textContent).toContain("iPad")
  expect(sideChat()).not.toBeNull()
})

it("[COMPANION-006|test|button-named,opens-big,button-goes] opens what stands beside a chat from its message box, with the chat at its side", async () => {
  const { fake } = await render()
  expect(companionButton()).toBeNull()
  let revision = 1000
  const stands = async (companions: readonly Companion[]) => {
    const transcript = { ...emptyTranscript("a"), companions, revision: ++revision }
    await act(async () => fake.emit({ kind: "transcript", transcript }))
    await frames()
  }
  await stands([phone])
  expect(companionButton()?.getAttribute("aria-label")).toBe("Open iPhone 17e, Running")
  shownApps.length = 0
  await act(async () => companionButton()?.click())
  await settle()
  await frames()
  expect(view()?.textContent).toContain("iPhone 17e")
  expect(sideChat()).not.toBeNull()
  expect(shownApps[0]).toMatchObject({
    appId: "phones",
    view: "phone",
    place: "focus",
    at: "udid-1",
    sessionId: "a",
  })
  await stands([{ ...phone, status: "Stopped" }])
  expect(view()?.textContent).toContain("Stopped")
  await stands([])
  expect(companionButton()).toBeNull()
  expect(view()?.textContent).toContain("iPhone 17e was closed")
  expect(view()?.querySelector("[data-drawn-app]")).toBeNull()
  expect(sideChat()).not.toBeNull()
})

it("[COMPANION-007|test|closes-behind] closes the big view once what its page asked for is open", async () => {
  const { fake } = await render()
  const transcript = { ...emptyTranscript("a"), companions: [phone], revision: 1001 }
  await act(async () => fake.emit({ kind: "transcript", transcript }))
  await frames()
  shownApps.length = 0
  await act(async () => companionButton()?.click())
  await settle()
  await frames()
  expect(view()).not.toBeNull()
  await act(async () => shownApps[0]?.onOpened?.())
  await settle()
  await frames()
  expect(view()).toBeNull()
})

it("[COMPANION-002|test|person-lets-go] takes it away from the chat and says when it couldn't", async () => {
  const { store, fake } = await render()
  const transcript = { ...emptyTranscript("a"), companions: [phone], revision: 1001 }
  await act(async () => fake.emit({ kind: "transcript", transcript }))
  await frames()
  await act(async () => companionButton()?.click())
  await settle()
  await frames()
  const remove = () =>
    view()?.querySelector<HTMLButtonElement>('[aria-label="Remove from chat"]')
  fake.refuse("removeCompanion", "unavailable")
  await act(async () => remove()?.click())
  await settle()
  expect(view()?.textContent).toContain("Couldn’t remove it")
  fake.refuse("removeCompanion", undefined)
  await act(async () => remove()?.click())
  await settle()
  await frames()
  expect(fake.calls).toContainEqual([
    "removeCompanion",
    "a",
    { appId: "phones", view: "phone" },
    "person",
  ])
  expect(view()).toBeNull()
  expect(store.getState().workspace.chatDetails.view).toBeNull()
})

it("[COMPANION-002|test|late-answer-closes-nothing-else] leaves alone what was opened while the answer was on its way", async () => {
  const { fake } = await render()
  const transcript = {
    ...emptyTranscript("a"),
    companions: [phone, tablet],
    revision: 1001,
  }
  await act(async () => fake.emit({ kind: "transcript", transcript }))
  await frames()
  const first = await companionRows()
  await act(async () => first[0]?.click())
  await settle()
  await frames()
  fake.hold("removeCompanion")
  await act(async () =>
    view()?.querySelector<HTMLButtonElement>('[aria-label="Remove from chat"]')?.click(),
  )
  const second = await companionRows()
  await act(async () => second[1]?.click())
  await settle()
  await frames()
  expect(view()?.textContent).toContain("iPad")
  await act(async () => fake.release("removeCompanion"))
  await settle()
  await frames()
  expect(view()?.textContent).toContain("iPad")
})

it("[COMPANION-006|test|not-known-here] says so when this version can't show what Nessa put beside the chat", async () => {
  const { fake } = await render()
  const own = { ...phone, appId: null }
  const transcript = { ...emptyTranscript("a"), companions: [own], revision: 1001 }
  await act(async () => fake.emit({ kind: "transcript", transcript }))
  await frames()
  await act(async () =>
    host.querySelector<HTMLButtonElement>("[data-companion]")?.click(),
  )
  await settle()
  await frames()
  expect(view()?.textContent).toContain("Can’t show iPhone 17e")
  expect(view()?.textContent).not.toContain("was closed")
})

const drawNothing = () => ({
  draw: async () => {},
  photo: async () => undefined,
  film: () => undefined,
  close: () => {},
})

it("[SIMVIEW-001,SIMVIEW-004,SIMVIEW-008|test|opens-from-the-menu,beside-the-chat,turned-off] opens before there is a phone, puts the phone that starts beside the chat, and takes it away when it is turned off", async () => {
  const source = sampleSimulators({ after: (_, run) => run() })
  const { store, fake } = await render({ source, draw: drawNothing })
  const companion = { appId: null, view: "simulator" }
  await act(
    async () =>
      void store.dispatch(openView({ kind: "companion", sessionId: "a", companion })),
  )
  await settle()
  await frames()
  const button = () => host.querySelector("[data-companion]")
  const press = async (name: string) => {
    const buttons = document.querySelectorAll<HTMLElement>("button, [role=menuitem]")
    const found = [...buttons].find(
      (each) => (each.getAttribute("aria-label") ?? each.textContent?.trim()) === name,
    )
    if (!found) throw new Error(`no ${name}`)
    await act(async () => found.click())
    await settle()
    await frames()
  }
  expect(sideChat()).not.toBeNull()
  expect(view()?.querySelector('[aria-label="Remove from chat"]')).toBeNull()
  expect(button()).toBeNull()
  await press("Start iPhone 17")
  expect(fake.calls).toContainEqual([
    "setCompanion",
    "a",
    { ...companion, at: "17", title: "iPhone 17", lends: "everything" },
    "person",
  ])
  expect(button()?.getAttribute("aria-label")).toBe("Open iPhone 17")
  await act(async () =>
    view()
      ?.querySelector(".phone-menu-button")
      ?.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true })),
  )
  await press("Turn off")
  expect(button()).toBeNull()
  expect(view()?.textContent).toContain("Start")
  expect(fake.calls).toContainEqual([
    "removeCompanion",
    "a",
    { ...companion, at: "17" },
    "person",
  ])
})

it("[SIMVIEW-008|test|late-answer] a phone that is off at last takes away only itself, also when its view was closed", async () => {
  const sample = sampleSimulators({ after: (_, run) => run() })
  let finish = () => {}
  const stopped = new Promise<void>((resolve) => {
    finish = resolve
  })
  const source = {
    ...sample,
    stop: async (phoneId: string) => {
      await stopped
      return sample.stop(phoneId)
    },
  }
  await sample.start("17")
  const { store, fake } = await render({ source, draw: drawNothing })
  const companion = { appId: null, view: "simulator" }
  const stands = async (at: string, revision: number) => {
    const companions = [{ ...companion, at, title: at }]
    const transcript = { ...emptyTranscript("a"), companions, revision }
    await act(async () => fake.emit({ kind: "transcript", transcript }))
    await frames()
  }
  await stands("17", 1001)
  await act(
    async () =>
      void store.dispatch(openView({ kind: "companion", sessionId: "a", companion })),
  )
  await settle()
  await frames()
  await act(async () =>
    view()
      ?.querySelector(".phone-menu-button")
      ?.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true })),
  )
  const off = [...document.querySelectorAll<HTMLElement>("[role=menuitem]")].find(
    (each) => each.textContent === "Turn off",
  )
  await act(async () => off?.click())
  await act(async () => void store.dispatch(closeView()))
  await settle()
  await stands("air", 1002)
  await act(async () => finish())
  await settle()
  await frames()
  expect(fake.calls).toContainEqual([
    "removeCompanion",
    "a",
    { ...companion, at: "17" },
    "person",
  ])
  expect(host.querySelector("[data-companion]")?.getAttribute("aria-label")).toBe(
    "Open air",
  )
})

it("[LINKPOP-009|test|chat-at-its-side] a page opened from a chat has that chat at its side, showing at once for a local page", async () => {
  const { store } = await render()
  const opened = async (url: string, sessionId: string | null) => {
    await act(async () => {
      store.dispatch(previewLink({ url, sessionId }))
      await import("../link-preview/link-preview")
    })
    await frames()
    const popUp = document.querySelector<HTMLElement>("[data-link-preview]")
    expect(popUp?.dataset.linkPreview).toBe(url)
    return [
      popUp?.dataset.sideChat,
      popUp?.querySelectorAll("[data-chat-views-side]").length,
    ]
  }
  expect(await opened("http://localhost:4173/", "a")).toEqual(["shown", 1])
  expect(await opened("https://one.test/", "a")).toEqual(["hidden", 0])
  await act(async () =>
    document
      .querySelector<HTMLElement>('[data-slot="focus-view-side-chat-toggle"]')
      ?.click(),
  )
  expect(document.querySelectorAll('[data-chat-views-side="a"]')).toHaveLength(1)
  expect(await opened("http://localhost:4173/", null)).toEqual([undefined, 0])
})
