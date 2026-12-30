// @vitest-environment jsdom
import { act } from "react"
import { createRoot } from "react-dom/client"
import { Provider } from "react-redux"
import { afterEach, beforeEach, describe, expect, it } from "vitest"
import { ClockProvider } from "../../../clock"
import { loadWorkspace } from "../../workspace/adapters/store/commands"
import { selectFocusedSessionId } from "../../workspace/adapters/store/selectors"
import { fakeSource, settle, testIndex, testStore } from "../../workspace/testing"
import { DecisionAnswersProvider } from "../../workspace/ui/decisions/decision-answers"
import { inMemoryIssues } from "../adapters/in-memory/in-memory-issues"
import { issuesActions } from "../adapters/store/issues-store"
import { shownTab, tabsOf } from "../adapters/store/places-slice"
import {
  chooseInNewTab,
  closeTab,
  pickChat,
  selectTab,
  showLibrary,
  showProject,
} from "../adapters/store/project-tabs-commands"
import { chatTabId, type NewTabChoice } from "../model/project-tabs"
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

async function render() {
  let index = testIndex()
  const store = testStore({ ...fakeSource(index), index: async () => index })
  await store.dispatch(loadWorkspace())
  await settle()
  const gateway = inMemoryIssues()
  gateway.seed({ projectId: "desktop", title: "One" })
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
  const run = (step: () => void) => act(async () => step())
  const open = (choice: NewTabChoice) =>
    run(() => {
      store.dispatch(issuesActions.newTabAdded({ project: "desktop" }))
      const tab = tabsOf(store.getState().issues.places, "desktop").front
      store.dispatch(chooseInNewTab("desktop", tab, choice))
    })
  const at = () => {
    const { places } = store.getState().issues
    const front = shownTab(places)
    if (front === null) return places.shown.kind
    const issue = front.tab?.kind === "tasks" ? front.tab.page : null
    return `${front.project}/${front.tab?.id ?? "lead"}${issue ? `/${issue}` : ""}`
  }
  const projectGoes = (project: string) =>
    act(async () => {
      index = {
        ...index,
        channels: index.channels.filter(({ id }) => id !== project),
        sessions: index.sessions.filter(({ channelId }) => channelId !== project),
      }
      await store.dispatch(loadWorkspace())
      await settle(20)
    })
  return { store, root, run, open, at, projectGoes }
}

const button = (label: string) =>
  host.querySelector<HTMLButtonElement>(
    `.workspace-titlebar-navigation button[aria-label^="${label}"]`,
  )
const press = (label: string) => act(async () => button(label)?.click())
const back = () => press("Go back")
const forward = () => press("Go forward")
const enabled = () => [!button("Go back")?.disabled, !button("Go forward")?.disabled]

describe("back and forward in the Issues layout", () => {
  it("[WINDOWTRAIL-001|test|places-in-order] walks back through tabs, a task, the library and every task, and forward again", async () => {
    const { store, root, run, open, at } = await render()
    expect(enabled()).toEqual([false, false])
    await run(() => store.dispatch(showProject("desktop")))
    await open({ kind: "tasks" })
    await run(() =>
      store.dispatch(issuesActions.taskOpened({ project: "desktop", issueId: "one" })),
    )
    await run(() => store.dispatch(showLibrary()))
    await run(() => store.dispatch(issuesActions.projectsListShown()))
    const trail = [
      "projects",
      "~library/lead",
      "desktop/tasks/one",
      "desktop/tasks",
      "desktop/lead",
      "all",
    ]
    const seen = [at()]
    while (enabled()[0]) {
      await back()
      seen.push(at())
    }
    expect(seen).toEqual(trail)
    expect(enabled()).toEqual([false, true])
    const again = [at()]
    while (enabled()[1]) {
      await forward()
      again.push(at())
    }
    expect(again).toEqual([...trail].reverse())
    await act(async () => root.unmount())
  })

  it("[WINDOWTRAIL-004|test|list-replaced-by-its-choice] goes back to the list of chats a chat was opened from", async () => {
    const { store, root, run, open, at } = await render()
    await run(() => store.dispatch(showProject("desktop")))
    await open({ kind: "chats" })
    await run(() => store.dispatch(pickChat("desktop", "a", false)))
    expect(at()).toBe(`desktop/${chatTabId("a")}`)
    expect(selectFocusedSessionId(store.getState())).toBe("a")
    await back()
    expect(at()).toBe("desktop/chats")
    await forward()
    expect(at()).toBe(`desktop/${chatTabId("a")}`)
    expect(selectFocusedSessionId(store.getState())).toBe("a")
    await act(async () => root.unmount())
  })

  it("[WINDOWTRAIL-004|test|closed-chat-tab] opens a chat again whose tab was closed", async () => {
    const { store, root, run, open, at } = await render()
    await run(() => store.dispatch(showProject("desktop")))
    await open({ kind: "chat", sessionId: "a" })
    await open({ kind: "chat", sessionId: "b" })
    await run(() => store.dispatch(selectTab("desktop", chatTabId("a"))))
    await run(() => store.dispatch(selectTab("desktop", chatTabId("b"))))
    await run(() => store.dispatch(closeTab("desktop", chatTabId("a"))))
    await back()
    expect(at()).toBe(`desktop/${chatTabId("a")}`)
    expect(selectFocusedSessionId(store.getState())).toBe("a")
    await act(async () => root.unmount())
  })

  it("[WINDOWTRAIL-002|test|gone-is-skipped] skips a closed web page and a project that went away", async () => {
    const { store, root, run, open, at, projectGoes } = await render()
    await run(() => store.dispatch(showProject("gateway")))
    await run(() => store.dispatch(showProject("desktop")))
    await open({ kind: "browser", url: "https://example.com" })
    const page = tabsOf(store.getState().issues.places, "desktop").front
    await run(() => store.dispatch(issuesActions.projectsListShown()))
    await run(() => store.dispatch(closeTab("desktop", page)))
    await run(() => store.dispatch(issuesActions.projectsListShown()))
    await projectGoes("gateway")
    const seen = []
    while (enabled()[0]) {
      await back()
      seen.push(at())
    }
    expect(seen).toEqual(["desktop/lead", "projects", "desktop/lead", "all"])
    await act(async () => root.unmount())
  })

  it("[WINDOWTRAIL-004|test|parked-tab] brings a parked tab to the front again", async () => {
    const { store, root, run, open, at } = await render()
    await run(() => store.dispatch(showProject("desktop")))
    await open({ kind: "chat", sessionId: "a" })
    await run(() =>
      store.dispatch(
        issuesActions.tabParked({ project: "desktop", tab: chatTabId("a") }),
      ),
    )
    await run(() => store.dispatch(issuesActions.projectsListShown()))
    await back()
    await back()
    expect(at()).toBe(`desktop/${chatTabId("a")}`)
    expect(shownTab(store.getState().issues.places)?.parked).not.toBeNull()
    await act(async () => root.unmount())
  })
})
