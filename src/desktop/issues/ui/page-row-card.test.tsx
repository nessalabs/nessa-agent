// @vitest-environment jsdom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { Provider } from "react-redux"
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest"
import { ClockProvider } from "../../../clock"
import { loadWorkspace } from "../../workspace/adapters/store/commands"
import { fakeSource, settle, testIndex, testStore } from "../../workspace/testing"
import { issuesActions } from "../adapters/store/issues-store"
import { tabsOf } from "../adapters/store/places-slice"
import { chooseInNewTab } from "../adapters/store/project-tabs-commands"
import { qualifyEntityId } from "../../workspace/model/gateway-id"
import { generalSpaceOf, spacesOf } from "../model/general-tabs"
import { GeneralTabs } from "./general-tabs"

const one = generalSpaceOf("one")
const two = generalSpaceOf("two")
const many = generalSpaceOf("many")

let host: HTMLDivElement
let root: Root
let store: ReturnType<typeof testStore>

function open(space: string, url: string) {
  store.dispatch(issuesActions.newTabAdded({ project: space }))
  const tab = tabsOf(store.getState().issues.places, space).front
  store.dispatch(chooseInNewTab(space, tab, { kind: "browser", url }))
}

beforeEach(async () => {
  ;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true
  localStorage.clear()
  host = document.createElement("div")
  document.body.append(host)
  store = testStore(fakeSource(testIndex()))
  await store.dispatch(loadWorkspace())
  await settle()
  open(one, "https://one.test/a")
  open(two, "https://two.test/b")
  open(many, "https://many.test/1")
  open(many, "https://many.test/2")
  vi.useFakeTimers()
  root = createRoot(host)
  await act(async () =>
    root.render(
      <Provider store={store}>
        <ClockProvider now={() => 0} elapsed={() => 0}>
          <GeneralTabs active />
        </ClockProvider>
      </Provider>,
    ),
  )
})

afterEach(async () => {
  await act(async () => root.unmount())
  host.remove()
  localStorage.clear()
  vi.useRealTimers()
})

function must<T>(found: T | null | undefined): T {
  if (found === null || found === undefined) throw new Error("not there")
  return found
}
const row = (space: string) =>
  must(host.querySelector<HTMLElement>(`[data-space="${space}"]`))
const card = () => document.querySelector<HTMLElement>(".page-row-card")
const host_ = () => card()?.querySelector(".project-tab-card-host")?.textContent ?? null
const wait = (ms: number) => act(async () => void vi.advanceTimersByTime(ms))
const move = (from: Element | null, to: Element | null, buttons = 0) =>
  act(async () => {
    from?.dispatchEvent(
      new MouseEvent("pointerout", { bubbles: true, relatedTarget: to, buttons }),
    )
    to?.dispatchEvent(
      new MouseEvent("pointerover", { bubbles: true, relatedTarget: from, buttons }),
    )
  })
const press = (label: string) =>
  act(async () => {
    must(card()?.querySelector<HTMLElement>(`[aria-label^="${label}"]`)).click()
  })
const places = () => store.getState().issues.places

describe("[BROWSERMARK-006] the card of a page alone in its row", () => {
  it("waits 1.5 seconds, then the next row's comes at once", async () => {
    await move(null, row(one))
    await wait(1_499)
    expect(card()).toBeNull()
    await wait(1)
    expect(host_()).toBe("one.test")
    await move(row(one), row(two))
    expect(host_()).toBe("two.test")
    await move(row(two), host)
    await wait(160)
    expect(card()).toBeNull()
    await move(host, row(one))
    expect(host_()).toBe("one.test")
    await move(row(one), host)
    await wait(160)
    await wait(400)
    await move(host, row(one))
    expect(card()).toBeNull()
  })

  it("stays while the pointer is on it, and goes once it leaves", async () => {
    await move(null, row(one))
    await wait(1_500)
    await move(row(one), host)
    await wait(100)
    await move(host, card())
    await wait(5_000)
    expect(host_()).toBe("one.test")
    await move(card(), host)
    await wait(159)
    expect(card()).not.toBeNull()
    await wait(1)
    expect(card()).toBeNull()
  })

  it("does not come for a pointer that left before 1.5 seconds", async () => {
    await move(null, row(one))
    await wait(1_400)
    await move(row(one), host)
    await wait(1_000)
    expect(card()).toBeNull()
    await move(host, row(two))
    expect(card()).toBeNull()
  })

  it("shows none for a row of several tabs, a press or a drag", async () => {
    await move(null, row(many))
    await wait(3_000)
    expect(card()).toBeNull()
    await move(row(many), row(one), 1)
    await wait(3_000)
    expect(card()).toBeNull()
    await move(row(one), host)
    await move(host, row(one))
    await wait(1_500)
    expect(card()).not.toBeNull()
    await act(async () => {
      row(one).dispatchEvent(new MouseEvent("pointerdown", { bubbles: true }))
    })
    expect(card()).toBeNull()
  })

  it("stays while its bookmark card is open, and goes with it", async () => {
    await move(null, row(one))
    await wait(1_500)
    await press("Bookmark this page")
    expect(document.querySelector(".bookmark-card")).not.toBeNull()
    await move(row(one), row(two))
    await wait(3_000)
    expect(host_()).toBe("one.test")
    await act(async () => {
      window.dispatchEvent(
        new KeyboardEvent("keydown", { key: "Escape", cancelable: true }),
      )
    })
    expect(document.querySelector(".bookmark-card")).toBeNull()
    await wait(160)
    expect(card()).toBeNull()
    await move(host, row(two))
    expect(host_()).toBe("two.test")
  })

  it("goes with its tab", async () => {
    await move(null, row(one))
    await wait(1_500)
    await act(async () => {
      store.dispatch(issuesActions.spaceClosed({ space: one }))
    })
    expect(card()).toBeNull()
  })
})

it("[BROWSERMARK-007] pins a row first, and Clear leaves it", async () => {
  expect(spacesOf(places().projects, places().parking)).toEqual([one, two, many])
  await move(null, row(two))
  await wait(1_500)
  await press("Pin")
  const rows = () =>
    [...host.querySelectorAll("[data-space]")].map((each) =>
      each.getAttribute("data-space"),
    )
  expect(rows()).toEqual([two, one, many])
  expect(tabsOf(places(), two).tabs).toHaveLength(1)
  await act(async () =>
    must(host.querySelector<HTMLElement>(".issues-side-clear")).click(),
  )
  expect(rows()).toEqual([two])
  expect(host.querySelector(".issues-side-clear")).toBeNull()
  await press("Unpin")
  expect(host.querySelector(".issues-side-clear")).not.toBeNull()
})

it("[BROWSERMARK-009] offers no bookmark of a cloud page's passing address, and asks with its own", async () => {
  await act(async () => {
    const tab = tabsOf(places(), one).front
    store.dispatch(
      issuesActions.browserMoved({
        project: one,
        tab,
        url: "http://127.0.0.1:61234/",
        title: "Preview",
        cloud: "http://localhost:3000/",
      }),
    )
  })
  await move(null, row(one))
  await wait(1_500)
  const mark = must(card()?.querySelector<HTMLButtonElement>(".browser-bookmark"))
  expect(mark.disabled).toBe(true)
  await press("Ask about this page")
  const text = JSON.stringify(store.getState().workspace.composerText)
  expect(text).toContain("http://localhost:3000/")
  expect(text).not.toContain("61234")
})

it("[BROWSERMARK-009] knows a cloud chat's page as passing before its port is open", async () => {
  const fresh = generalSpaceOf("fresh")
  await act(async () => {
    store.dispatch(issuesActions.projectShown({ project: fresh, draftId: "draft" }))
    store.dispatch(
      issuesActions.browserOpened({
        project: fresh,
        url: "http://localhost:3000/",
        origin: qualifyEntityId("cloud", "chat"),
      }),
    )
  })
  await move(null, row(fresh))
  await wait(1_500)
  const mark = must(card()?.querySelector<HTMLButtonElement>(".browser-bookmark"))
  expect(mark.disabled).toBe(true)
  await act(async () => row(fresh).focus())
  await act(async () => {
    row(fresh).dispatchEvent(
      new MouseEvent("contextmenu", { bubbles: true, cancelable: true }),
    )
  })
  const item = must(
    [...document.querySelectorAll('[role="menuitem"]')].find(
      (each) => each.textContent === "Bookmark",
    ),
  )
  expect(item.getAttribute("aria-disabled")).toBe("true")
})

it("[BROWSERMARK-008] opens a chat beside the page with its address, unsent", async () => {
  await move(null, row(one))
  await wait(1_500)
  await press("Ask about this page")
  expect(card()).toBeNull()
  const tabs = tabsOf(places(), one)
  expect(tabs.tabs.map((tab) => tab.kind)).toEqual(["browser", "chat"])
  const chat = tabs.tabs[1]
  if (chat?.kind !== "chat") throw new Error("no chat")
  expect(tabs.front).toBe(chat.id)
  const workspace = store.getState().workspace
  expect(JSON.stringify(workspace.composerText[chat.sessionId])).toContain(
    "https://one.test/a",
  )
  expect(workspace.sessions[chat.sessionId]).toBeUndefined()
})

it("[BROWSERMARK-007] drops a row beside pinned ones where its group begins or ends", async () => {
  const rows = () =>
    [...host.querySelectorAll("[data-space]")].map((each) =>
      each.getAttribute("data-space"),
    )
  const drop = (space: string, before: string | null) =>
    act(async () => void store.dispatch(issuesActions.spaceMoved({ space, before })))
  await act(async () => {
    store.dispatch(issuesActions.spacePinned({ space: many, pinned: true }))
  })
  expect(rows()).toEqual([many, one, two])
  await drop(two, many)
  expect(rows()).toEqual([many, two, one])
  await drop(many, null)
  expect(rows()).toEqual([many, two, one])
})
