// @vitest-environment jsdom
import { act } from "react"
import { createRoot } from "react-dom/client"
import { Provider } from "react-redux"
import { afterEach, beforeEach, describe, expect, it } from "vitest"
import { ClockProvider } from "../../../clock"
import { loadWorkspace } from "../../workspace/adapters/store/commands"
import { workspaceActions } from "../../workspace/adapters/store/slice"
import {
  fakeSource,
  settle,
  summary,
  testIndex,
  testStore,
} from "../../workspace/testing"
import {
  inMemoryIssues,
  type InMemoryIssues,
} from "../adapters/in-memory/in-memory-issues"
import {
  issuesActions,
  selectCreating,
  selectIssuesShown,
} from "../adapters/store/issues-store"
import { tabsOf, type PlacesState } from "../adapters/store/places-slice"
import { chooseInNewTab } from "../adapters/store/project-tabs-commands"
import type { NewTabChoice } from "../model/project-tabs"
import { DecisionAnswersProvider } from "../../workspace/ui/decisions/decision-answers"
import { IssuesProvider } from "./issues-context"
import { IssuesLayout } from "./issues-layout"

function fromNewTab(
  store: {
    dispatch: (action: never) => unknown
    getState: () => { issues: { places: PlacesState } }
  },
  project: string,
  choice: NewTabChoice,
) {
  const dispatch = store.dispatch as (action: unknown) => unknown
  dispatch(issuesActions.newTabAdded({ project }))
  const tab = tabsOf(store.getState().issues.places, project).front
  dispatch(chooseInNewTab(project, tab, choice))
}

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

const timers = { now: () => 1_700_000_000_000, after: () => () => undefined }

async function render(
  options: { waiting?: boolean; seed?: (gateway: InMemoryIssues) => void } = {},
) {
  const base = testIndex()
  const index = !options.waiting
    ? base
    : {
        ...base,
        sessions: [
          ...base.sessions,
          summary("w", "gateway", 500, "needs-you", {
            ask: {
              askId: "ask-1",
              question: "Ship it?",
              choices: [
                { label: "Ship", consequence: "It goes out.", undo: "easy" },
                { label: "Wait", consequence: "It waits.", undo: "costly" },
              ],
              recommended: 0,
              reason: "Nothing else waits on it.",
            },
          }),
        ],
      }
  const store = testStore(fakeSource(index))
  await store.dispatch(loadWorkspace())
  await settle()
  const gateway = inMemoryIssues()
  gateway.seed({ projectId: "desktop", title: "One" })
  gateway.seed({ projectId: "desktop", title: "Two" })
  gateway.seed({ projectId: "desktop", title: "Old", status: "done" })
  gateway.seed({ projectId: "gateway", title: "Three" })
  options.seed?.(gateway)
  const root = createRoot(host)
  await act(async () =>
    root.render(
      <Provider store={store}>
        <ClockProvider now={() => 1000} elapsed={() => 1000}>
          <DecisionAnswersProvider>
            <IssuesProvider
              source={{ gateway: (id) => (id === "local" ? gateway : undefined) }}
              timers={timers}
              newId={() => "id"}
            >
              <IssuesLayout hostKind="browser" browserSurface />
            </IssuesProvider>
          </DecisionAnswersProvider>
        </ClockProvider>
      </Provider>,
    ),
  )
  await act(async () => settle(20))
  return { store, root, gateway }
}

const rows = () =>
  [...host.querySelectorAll<HTMLElement>(".issues-side [data-row]")].map((row) =>
    row.getAttribute("aria-label"),
  )

const row = (label: string) =>
  [...host.querySelectorAll<HTMLElement>(".issues-side [data-row]")].find((each) =>
    each.getAttribute("aria-label")?.startsWith(label),
  )

const current = () =>
  [...host.querySelectorAll('.issues-side [aria-current="page"]')].map((each) =>
    each.getAttribute("aria-label"),
  )

const tabs = () =>
  [...host.querySelectorAll<HTMLElement>(".project-tabs [role='tab']")].map((tab) => ({
    label: tab.getAttribute("title"),
    selected: tab.getAttribute("aria-selected") === "true",
  }))

const listRow = (title: string) =>
  [...host.querySelectorAll<HTMLElement>(".issues-list-row")].find((each) =>
    each.textContent?.includes(title),
  )

describe("the Issues sidebar", () => {
  it("counts open tasks per project and in all", async () => {
    const { root } = await render()
    expect(rows()).toEqual([
      "Tasks, 3",
      "Library",
      "desktop, 2 open",
      "empty",
      "gateway, 1 open",
    ])
    await act(async () => root.unmount())
  })

  it("shows Needs you only while a decision waits and opens the Needs you viewer from it", async () => {
    const { root, store } = await render({ waiting: true })
    expect(rows()).toContain("Needs you, 1 waits on you")
    const opened: unknown[] = []
    const heard = (event: Event) => opened.push((event as CustomEvent).detail)
    window.addEventListener("nessa:open-decisions", heard)
    await act(async () => row("Needs you")?.click())
    window.removeEventListener("nessa:open-decisions", heard)
    expect(opened).toEqual([{}])
    expect(store.getState().workspace.content).toBe("panes")
    expect(current()).toEqual(["Tasks, 3"])
    expect(rows().some((label) => label?.startsWith("Agents"))).toBe(false)
    await act(async () => root.unmount())
  })

  it("follows the feed: a new task and a closed one move the counts", async () => {
    const { root, gateway } = await render()
    await act(async () => {
      gateway.seed({ projectId: "gateway", title: "Four" })
      const first = gateway.issues("desktop").find((issue) => issue.title === "One")
      if (first) gateway.touch(first.issueId, { status: "done" })
      await settle(20)
    })
    expect(rows().slice(0, 1)).toEqual(["Tasks, 3"])
    expect(row("desktop")?.getAttribute("aria-label")).toBe("desktop, 1 open")
    expect(row("gateway")?.getAttribute("aria-label")).toBe("gateway, 2 open")
    await act(async () => root.unmount())
  })

  it("drops a project the person can no longer read from the counts", async () => {
    const { root, gateway } = await render()
    await act(async () => {
      gateway.revoke("gateway")
      await settle(20)
    })
    expect(row("gateway")?.getAttribute("aria-label")).toBe("gateway")
    expect(rows()[0]).toBe("Tasks, 2")
    await act(async () => root.unmount())
  })

  it("marks the place shown, and goes to every project's tasks and to one project", async () => {
    const { store, root } = await render()
    expect(current()).toEqual(["Tasks, 3"])
    const all = host.querySelector(".issues-view[data-scope='all']")
    expect(all?.tagName).toBe("SECTION")
    expect(all?.getAttribute("aria-label")).toBe("Tasks")
    expect(all?.querySelector("h1, header")).toBeNull()
    expect(all?.firstElementChild?.classList.contains("issues-tabs-row")).toBe(true)
    expect(host.querySelectorAll(".issues-list-row")).toHaveLength(3)
    await act(async () => row("gateway")?.click())
    expect(selectIssuesShown(store.getState())).toEqual({
      kind: "project",
      project: "gateway",
    })
    expect(current()).toEqual(["gateway, 1 open"])
    expect(tabs()).toEqual([{ label: "gateway lead", selected: true }])
    await act(async () => row("Tasks")?.click())
    expect(selectIssuesShown(store.getState())).toEqual({ kind: "all" })
    await act(async () => root.unmount())
  })

  it("opens a task from every project's list on its own page, and comes back", async () => {
    const { store, root } = await render()
    await act(async () => listRow("Three")?.click())
    expect(selectIssuesShown(store.getState())).toMatchObject({
      kind: "page",
      project: "gateway",
    })
    expect(current()).toEqual(["Tasks, 3"])
    await act(async () =>
      host.querySelector<HTMLElement>("[aria-label='Back to the tasks']")?.click(),
    )
    expect(selectIssuesShown(store.getState())).toEqual({ kind: "all" })
    await act(async () => root.unmount())
  })

  it("offers a new task in every project's list only for a project that keeps its own", async () => {
    const { root } = await render({
      seed: (gateway) =>
        void gateway.setSource({
          project: "desktop",
          source: { kind: "github", repository: "nessalabs/desktop-app" },
        }),
    })
    const newTask = () =>
      [
        ...host.querySelectorAll<HTMLElement>(".issues-view[data-scope='all'] button"),
      ].find((each) => each.textContent?.includes("New task"))
    await act(async () => settle(20))
    expect(host.querySelector(".issues-view[data-scope='all']")).not.toBeNull()
    expect(newTask()).toBeUndefined()
    await act(async () => row("gateway")?.click())
    await act(async () => row("Tasks")?.click())
    await act(async () => settle(20))
    expect(newTask()).toBeDefined()
    await act(async () => root.unmount())
  })

  it("puts a new task beside the search, and asks for one from there", async () => {
    const { store, root } = await render()
    const tabsRow = host.querySelector(".issues-view[data-scope='all'] .issues-tabs-row")
    const search = tabsRow?.querySelector(".issues-search")
    const newTask = tabsRow?.querySelector<HTMLButtonElement>(".issues-new-button")
    expect(newTask?.textContent).toContain("New task")
    expect(search?.nextElementSibling).toBe(newTask)
    expect(selectCreating(store.getState())).toBe(false)
    await act(async () => newTask?.click())
    expect(selectCreating(store.getState())).toBe(true)
    expect(
      document.querySelector("[aria-label='What should be true when this is done?']"),
    ).not.toBeNull()
    await act(async () => root.unmount())
  })

  it("names every project's tasks for the computer it is filtered to", async () => {
    const { store, root } = await render()
    const gateway = (gatewayId: string, label: string, isLocal: boolean) => ({
      gatewayId,
      label,
      url: `ws://${gatewayId}`,
      isLocal,
      status: "connected" as const,
      updatedAtMs: 0,
    })
    const all = () => host.querySelector(".issues-view[data-scope='all']")
    await act(async () => {
      store.dispatch(
        workspaceActions.gatewaysUpdated({
          gateways: [
            gateway("local", "This Mac", true),
            gateway("desk", "dev-desktop", false),
          ],
        }),
      )
      await settle(20)
    })
    expect(all()?.getAttribute("aria-label")).toBe("Tasks")
    await act(async () => {
      window.dispatchEvent(new CustomEvent("nessa:computer-filter", { detail: "desk" }))
      await settle(20)
    })
    expect(all()?.getAttribute("aria-label")).toBe("Tasks on dev-desktop")
    await act(async () => {
      window.dispatchEvent(new CustomEvent("nessa:computer-filter", { detail: "all" }))
      await settle(20)
    })
    expect(all()?.getAttribute("aria-label")).toBe("Tasks")
    await act(async () => root.unmount())
  })

  it("walks its rows with the arrow keys", async () => {
    const { root } = await render()
    row("Tasks")?.focus()
    const key = (name: string) =>
      document.activeElement?.dispatchEvent(
        new KeyboardEvent("keydown", { key: name, bubbles: true }),
      )
    await act(async () => key("ArrowDown"))
    expect(document.activeElement?.getAttribute("aria-label")).toBe("Library")
    await act(async () => key("ArrowDown"))
    expect(document.activeElement?.getAttribute("aria-label")).toBe("desktop, 2 open")
    await act(async () => key("End"))
    expect(document.activeElement?.getAttribute("aria-label")).toBe("gateway, 1 open")
    await act(async () => key("Home"))
    expect(document.activeElement?.getAttribute("aria-label")).toBe("Tasks, 3")
    await act(async () => root.unmount())
  })
})

describe("a project's tabs", () => {
  it("keeps a task opened with ⌘ in a tab behind the list, and its Back goes to the list", async () => {
    const { store, root } = await render()
    await act(async () => row("desktop")?.click())
    await act(async () => {
      fromNewTab(store, "desktop", { kind: "tasks" })
      await settle(20)
    })
    expect(tabs()).toEqual([
      { label: "desktop lead", selected: false },
      { label: "Tasks", selected: true },
    ])
    await act(async () =>
      listRow("One")?.dispatchEvent(
        new MouseEvent("click", { bubbles: true, metaKey: true }),
      ),
    )
    expect(tabs()).toEqual([
      { label: "desktop lead", selected: false },
      { label: "Tasks", selected: true },
      { label: "One", selected: false },
    ])
    const one = host.querySelector<HTMLElement>(".project-tabs [role='tab'][title='One']")
    await act(async () => one?.click())
    expect(host.querySelector(".issue-detail-title")?.textContent).toBe("One")
    await act(async () =>
      host.querySelector<HTMLElement>("[aria-label='Back to the tasks']")?.click(),
    )
    expect(tabs().find((tab) => tab.selected)?.label).toBe("Tasks")
    await act(async () =>
      host.querySelector<HTMLElement>("[aria-label='Close One']")?.click(),
    )
    expect(tabs().map((tab) => tab.label)).toEqual(["desktop lead", "Tasks"])
    await act(async () => root.unmount())
  })

  it("keeps each project's tabs, comes back to its front tab on one click, and to its lead on two", async () => {
    const { store, root } = await render()
    await act(async () => row("desktop")?.click())
    await act(async () => {
      fromNewTab(store, "desktop", { kind: "tasks" })
      await settle(20)
    })
    await act(async () => row("gateway")?.click())
    expect(tabs()).toEqual([{ label: "gateway lead", selected: true }])
    await act(async () => row("desktop")?.click())
    expect(tabs().find((tab) => tab.selected)?.label).toBe("Tasks")
    await act(async () =>
      row("desktop")?.dispatchEvent(new MouseEvent("dblclick", { bubbles: true })),
    )
    expect(tabs().find((tab) => tab.selected)?.label).toBe("desktop lead")
    await act(async () => root.unmount())
  })
})

describe("making things from the Tasks layout", () => {
  it("offers a new project from the Projects row", async () => {
    const { root } = await render()
    const head = host.querySelector<HTMLElement>(".issues-side-head")
    expect(head?.textContent).toContain("Projects")
    expect(head?.querySelector("button[aria-label='New project']")).not.toBeNull()
    await act(async () => root.unmount())
  })

  it("asks for a new task in a project on its Tasks tab, and closes it again", async () => {
    const { store, root } = await render()
    await act(async () => row("desktop")?.click())
    await act(async () => {
      store.dispatch(issuesActions.newTaskAsked())
      await settle(20)
    })
    expect(tabs().find((tab) => tab.selected)?.label).toBe("Tasks")
    expect(store.getState().issues.places.creating).toBe(true)
    expect(
      host.ownerDocument.querySelector(
        "[aria-label='What should be true when this is done?']",
      ),
    ).not.toBeNull()
    await act(async () => {
      store.dispatch(issuesActions.newTaskClosed())
      await settle(20)
    })
    expect(store.getState().issues.places.creating).toBe(false)
    await act(async () => root.unmount())
  })
})
