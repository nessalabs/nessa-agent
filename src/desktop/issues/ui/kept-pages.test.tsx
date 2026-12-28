// @vitest-environment jsdom
import { act, useEffect } from "react"
import { createRoot } from "react-dom/client"
import { Provider } from "react-redux"
import { afterEach, beforeEach, expect, it, vi } from "vitest"
import { BrowserRuntimeProvider } from "../../browser/browser-runtime"
import { PageSlot } from "../../browser/page-slot"
import { loadWorkspace } from "../../workspace/adapters/store/commands"
import { fakeSource, settle, testIndex, testStore } from "../../workspace/testing"
import { issuesActions } from "../adapters/store/issues-store"
import { openTabFrom } from "../adapters/store/link-landing"
import { shownTab, tabsOf } from "../adapters/store/places-slice"
import { chooseInNewTab, closeTab } from "../adapters/store/project-tabs-commands"
import { generalSpaceOf } from "../model/general-tabs"
import { useIssuesSelector } from "./issues-selector"
import {
  KeptPages,
  KeptPagesProvider,
  useKeptPages,
  usePlacesPlaying,
} from "./kept-pages"

const { log, tell } = vi.hoisted(() => ({
  log: [] as string[],
  tell: new Map<
    string,
    (at: { url: string; favicon: string; audible?: boolean }) => void
  >(),
}))
vi.mock("../../model/project-mock", () => ({ projectMockOn: false }))
vi.mock("../../browser/browser-view", () => ({
  BrowserView: function View({
    active,
    initialUrl,
    onLocationChange,
    tabId,
  }: {
    active: boolean
    initialUrl: string
    onLocationChange: (at: { url: string; favicon: string }) => void
    tabId: string
  }) {
    useEffect(() => {
      log.push(`open ${tabId}`)
      return () => void log.push(`close ${tabId}`)
    }, [tabId])
    useEffect(() => {
      const before = tell.has(tabId)
      tell.set(tabId, onLocationChange)
      if (!before) onLocationChange({ url: initialUrl, favicon: `icon ${tabId}` })
    }, [initialUrl, onLocationChange, tabId])
    return <p data-view={tabId} data-active={active} />
  },
}))

function Shown() {
  const front = useIssuesSelector(({ issues }) => shownTab(issues.places)?.tab?.id)
  const { favicons } = useKeptPages()
  if (front === undefined) return null
  return (
    <article key={front} data-icon={favicons.get(front)}>
      <PageSlot pageId={front} pane={1} multi={false} />
    </article>
  )
}

function Playing() {
  return <output>{[...usePlacesPlaying()].join(" ")}</output>
}

const one = generalSpaceOf("one")
const two = generalSpaceOf("two")
const host = document.createElement("div")
let root: ReturnType<typeof createRoot>

beforeEach(() => {
  vi.stubGlobal("IS_REACT_ACT_ENVIRONMENT", true)
  log.length = 0
  tell.clear()
  root = createRoot(host)
})
afterEach(async () => {
  await act(async () => root.unmount())
  vi.unstubAllGlobals()
})

async function twoPages() {
  const store = testStore(fakeSource(testIndex()))
  await store.dispatch(loadWorkspace())
  await settle()
  await act(async () =>
    root.render(
      <Provider store={store}>
        <BrowserRuntimeProvider>
          <KeptPagesProvider>
            <Shown />
            <Playing />
            <KeptPages />
          </KeptPagesProvider>
        </BrowserRuntimeProvider>
      </Provider>,
    ),
  )
  const places = () => store.getState().issues.places
  const open = (space: string, url: string) =>
    act(async () => {
      store.dispatch(issuesActions.newTabAdded({ project: space }))
      const tab = tabsOf(places(), space).front
      store.dispatch(chooseInNewTab(space, tab, { kind: "browser", url }))
    })
  await open(one, "https://one.test/")
  const first = tabsOf(places(), one).front
  await open(two, "https://two.test/")
  const second = tabsOf(places(), two).front
  const show = (project: string) =>
    act(async () => {
      store.dispatch(issuesActions.projectShown({ project, draftId: "draft" }))
    })
  return { store, places, first, second, show }
}

it("[BROWTAB-003|component|another-place] keeps a page open while another place is shown and draws the same one on return", async () => {
  const { first, second, show } = await twoPages()
  expect(first).not.toBe(second)
  expect(host.querySelector("[data-view]")?.getAttribute("data-view")).toBe(second)
  await show(one)
  const view = host.querySelector("[data-view]")
  expect(view?.getAttribute("data-view")).toBe(first)
  expect(view?.getAttribute("data-active")).toBe("true")
  expect(host.querySelector("article")?.getAttribute("data-icon")).toBe(`icon ${first}`)
  await act(async () => {})
  await show(two)
  await show(one)
  expect(host.querySelector("[data-view]")).toBe(view)
  expect(log).toEqual([`open ${first}`, `open ${second}`])
})

it("[BROWTAB-003|component|closed] closes a page with its tab, also from another place", async () => {
  const { store, first, second, show } = await twoPages()
  await act(async () => {
    store.dispatch(closeTab(one, first))
  })
  expect(log).toEqual([`open ${first}`, `open ${second}`, `close ${first}`])
  await show(two)
  expect(host.querySelector("[data-view]")?.getAttribute("data-view")).toBe(second)
})

it("[BROWTAB-004|component|out-of-sight] opens a tab an unseen page asks for behind, in its own place", async () => {
  const { store, places, first, second } = await twoPages()
  await act(async () => {
    store.dispatch(openTabFrom(one, { url: "https://ad.test/" }))
  })
  expect(shownTab(places())?.tab?.id).toBe(second)
  expect(tabsOf(places(), one).front).toBe(first)
  expect(tabsOf(places(), one).tabs).toHaveLength(2)
  await act(async () => {
    store.dispatch(openTabFrom(two, { url: "https://link.test/" }))
  })
  expect(shownTab(places())?.tab).toMatchObject({ url: "https://link.test/" })
})

it("[BROWTAB-006|component|elsewhere] names the place an unseen page plays sound in, also once docked and back", async () => {
  const { store, places, first, second } = await twoPages()
  const playing = () => host.querySelector("output")?.textContent
  const sound = (audible: boolean) =>
    act(async () =>
      tell.get(first)?.({ url: "https://one.test/", favicon: "icon", audible }),
    )
  expect(shownTab(places())?.tab?.id).toBe(second)
  expect(playing()).toBe("")
  await sound(true)
  expect(playing()).toBe(one)
  await act(async () => {
    store.dispatch(issuesActions.tabParked({ project: one, tab: first }))
  })
  const [docked] = places().parking.parked
  expect(playing()).toBe(one)
  await sound(false)
  expect(playing()).toBe("")
  await sound(true)
  await act(async () => {
    store.dispatch(issuesActions.parkedClosed({ key: docked?.key ?? "" }))
  })
  expect(playing()).toBe("")
})
