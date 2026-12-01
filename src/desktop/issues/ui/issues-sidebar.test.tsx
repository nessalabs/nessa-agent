// @vitest-environment jsdom
import { act } from "react"
import { createRoot } from "react-dom/client"
import { Provider } from "react-redux"
import { afterEach, beforeEach, describe, expect, it } from "vitest"
import { ClockProvider } from "../../../clock"
import { loadWorkspace } from "../../workspace/adapters/store/commands"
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
import { selectIssuesShown } from "../adapters/store/issues-store"
import { DecisionAnswersProvider } from "../../workspace/ui/decisions/decision-answers"
import { IssuesProvider } from "./issues-context"
import { IssuesLayout } from "./issues-layout"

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

describe("the Issues sidebar", () => {
  it("counts open issues per project and in all, and running sessions", async () => {
    const { root } = await render()
    expect(rows()).toEqual([
      "Issues, 3",
      "Agents, 1 running",
      "desktop, 2 open",
      "empty",
      "gateway, 1 open",
    ])
    expect(
      row("Agents")?.closest("li")?.querySelector(".issues-side-count")?.textContent,
    ).toBe("1")
    await act(async () => root.unmount())
  })

  it("shows Needs you only while a decision waits and opens the Needs you viewer from it, and Agents opens the Agents place, never the workspace overview", async () => {
    const { root, store } = await render({ waiting: true })
    expect(rows()).toContain("Needs you, 1 waits on you")
    const opened: unknown[] = []
    const heard = (event: Event) => opened.push((event as CustomEvent).detail)
    window.addEventListener("nessa:open-decisions", heard)
    await act(async () => row("Needs you")?.click())
    window.removeEventListener("nessa:open-decisions", heard)
    expect(opened).toEqual([{}])
    expect(store.getState().workspace.content).toBe("panes")
    expect(current()).toEqual(["desktop, 2 open"])
    await act(async () => row("Agents")?.click())
    expect(store.getState().workspace.content).toBe("panes")
    expect(store.getState().issues.places.shown.kind).toBe("agents")
    expect(current()).toEqual([expect.stringMatching(/^Agents/)])
    await act(async () => row("Issues")?.click())
    expect(store.getState().workspace.content).toBe("panes")
    expect(current()).toEqual(["Issues, 3"])
    expect(host.querySelectorAll(".issues-list-row")).toHaveLength(3)
    await act(async () => row("Agents")?.click())
    await act(async () => row("gateway")?.click())
    expect(store.getState().workspace.content).toBe("panes")
    expect(current()).toEqual(["gateway, 1 open"])
    await act(async () => root.unmount())
  })

  it("follows the feed: a new issue and a closed one move the counts", async () => {
    const { root, gateway } = await render()
    await act(async () => {
      gateway.seed({ projectId: "gateway", title: "Four" })
      const first = gateway.issues("desktop").find((issue) => issue.title === "One")
      if (first) gateway.touch(first.issueId, { status: "done" })
      await settle(20)
    })
    expect(rows().slice(0, 1)).toEqual(["Issues, 3"])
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
    expect(rows()[0]).toBe("Issues, 2")
    await act(async () => root.unmount())
  })

  it("marks the place shown, and goes to every project's issues and back to one", async () => {
    const { store, root } = await render()
    expect(current()).toEqual(["desktop, 2 open"])
    await act(async () => row("Issues")?.click())
    expect(selectIssuesShown(store.getState())).toEqual({ kind: "issues", scope: "all" })
    expect(current()).toEqual(["Issues, 3"])
    expect(
      host.querySelector(".issues-view[data-scope='all'] .issues-title")?.textContent,
    ).toBe("Issues")
    expect(host.querySelectorAll(".issues-list-row")).toHaveLength(3)
    await act(async () => row("gateway")?.click())
    expect(selectIssuesShown(store.getState())).toEqual({
      kind: "issues",
      scope: "project",
    })
    expect(store.getState().workspace.view.channelId).toBe("gateway")
    expect(current()).toEqual(["gateway, 1 open"])
    await act(async () => root.unmount())
  })

  it("opens an issue from every project's list on its own project's page, and comes back", async () => {
    const { store, root } = await render()
    await act(async () => row("Issues")?.click())
    const three = [...host.querySelectorAll<HTMLElement>(".issues-list-row")].find(
      (each) => each.textContent?.includes("Three"),
    )
    await act(async () => three?.click())
    expect(selectIssuesShown(store.getState())).toMatchObject({
      kind: "page",
      project: "gateway",
      from: "all",
    })
    expect(current()).toEqual(["Issues, 3"])
    await act(async () =>
      host.querySelector<HTMLElement>("[aria-label='Back to the issues']")?.click(),
    )
    expect(selectIssuesShown(store.getState())).toEqual({ kind: "issues", scope: "all" })
    await act(async () => root.unmount())
  })

  it("offers a new issue in every project's list only for a project that keeps its own", async () => {
    const { root } = await render({
      seed: (gateway) =>
        void gateway.setSource({
          project: "desktop",
          source: { kind: "github", repository: "nessalabs/desktop-app" },
        }),
    })
    const newIssue = () =>
      [
        ...host.querySelectorAll<HTMLElement>(".issues-view[data-scope='all'] button"),
      ].find((each) => each.textContent?.includes("New issue"))
    await act(async () => row("Issues")?.click())
    await act(async () => settle(20))
    expect(host.querySelector(".issues-view[data-scope='all']")).not.toBeNull()
    expect(newIssue()).toBeUndefined()
    await act(async () => row("gateway")?.click())
    await act(async () => row("Issues")?.click())
    await act(async () => settle(20))
    expect(newIssue()).toBeDefined()
    await act(async () => root.unmount())
  })

  it("walks its rows with the arrow keys", async () => {
    const { root } = await render()
    row("Issues")?.focus()
    const key = (name: string) =>
      document.activeElement?.dispatchEvent(
        new KeyboardEvent("keydown", { key: name, bubbles: true }),
      )
    await act(async () => key("ArrowDown"))
    expect(document.activeElement?.getAttribute("aria-label")).toBe("Agents, 1 running")
    await act(async () => key("End"))
    expect(document.activeElement?.getAttribute("aria-label")).toBe("gateway, 1 open")
    await act(async () => key("Home"))
    expect(document.activeElement?.getAttribute("aria-label")).toBe("Issues, 3")
    await act(async () => root.unmount())
  })
})
