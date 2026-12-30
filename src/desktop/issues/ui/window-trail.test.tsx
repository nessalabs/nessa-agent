// @vitest-environment jsdom
import { act } from "react"
import { createRoot } from "react-dom/client"
import { Provider } from "react-redux"
import { afterEach, beforeEach, describe, expect, it } from "vitest"
import { ClockProvider } from "../../../clock"
import { DEFAULT_CHANNEL_ID } from "../../workspace/model/gateway-id"
import {
  focusPane,
  loadWorkspace,
  openBeside,
  openSession,
  openTerminalBeside,
  showContent,
} from "../../workspace/adapters/store/commands"
import type { TerminalEntry } from "../../workspace/model/terminal"
import { panesOf } from "../../split-panes/model/pane-layout"
import { workspaceActions } from "../../workspace/adapters/store/slice"
import { selectFocusedSessionId } from "../../workspace/adapters/store/selectors"
import {
  fakeSource,
  settle,
  shownIn,
  summary,
  testIndex,
  testStore,
} from "../../workspace/testing"
import { DecisionAnswersProvider } from "../../workspace/ui/decisions/decision-answers"
import { inMemoryIssues } from "../adapters/in-memory/in-memory-issues"
import { issuesActions } from "../adapters/store/issues-store"
import { shownTab, tabsOf } from "../adapters/store/places-slice"
import {
  chooseInNewTab,
  closeTab,
  peekChat,
  pickChat,
  selectTab,
  showLead,
  showLibrary,
  showProject,
  spinOffTab,
} from "../adapters/store/project-tabs-commands"
import { leadOf } from "../adapters/store/project-tabs-root"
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

const looseTerminal: TerminalEntry = {
  id: `t_${"9".repeat(32)}`,
  title: "shell",
  kind: "shell",
  channelId: DEFAULT_CHANNEL_ID,
  requestId: "req-9",
  folder: "/tmp/project",
  shell: "/bin/zsh",
  runsOn: "here",
  startedAtMs: 1_000,
  state: "running",
}

const timers = { now: () => 1_700_000_000_000, after: () => () => undefined }

async function render(looseIn?: string, lead?: string) {
  let index = testIndex()
  const led = index.sessions.find(({ id }) => id === lead)?.channelId
  index = {
    ...index,
    channels: index.channels.map((each) =>
      each.id === led
        ? { ...each, coordinatorConversationId: lead, coordinatorOn: true }
        : each,
    ),
  }
  if (looseIn !== undefined)
    index = {
      ...index,
      channels: [
        ...index.channels,
        { id: looseIn, name: "No project", sectionId: "labs", private: false, topic: "" },
      ],
      sessions: [...index.sessions, summary("loose", looseIn, 50)],
    }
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
  const chatGoes = (sessionId: string) =>
    act(async () => {
      index = {
        ...index,
        sessions: index.sessions.filter(({ id }) => id !== sessionId),
      }
      await store.dispatch(loadWorkspace())
      await settle(20)
    })
  return { store, root, run, open, at, projectGoes, chatGoes }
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
    await open({ kind: "chat", sessionId: "b" })
    await run(() =>
      store.dispatch(
        issuesActions.tabParked({ project: "desktop", tab: chatTabId("b") }),
      ),
    )
    await run(() => store.dispatch(issuesActions.projectsListShown()))
    await back()
    await back()
    expect(at()).toBe(`desktop/${chatTabId("b")}`)
    expect(shownTab(store.getState().issues.places)?.parked).not.toBeNull()
    await act(async () => root.unmount())
  })

  it("[WINDOWTRAIL-001|test|chat-outside-projects] remembers a chat of no project, and notices a move that only the places know of", async () => {
    const { store, root, run, at } = await render(DEFAULT_CHANNEL_ID)
    await run(() => store.dispatch(issuesActions.projectsListShown()))
    await run(() => store.dispatch(openSession({ sessionId: "loose" })))
    expect(at()).toBe("panes")
    await run(() => store.dispatch(issuesActions.allShown()))
    await back()
    expect([at(), selectFocusedSessionId(store.getState())]).toEqual(["panes", "loose"])
    expect(enabled()).toEqual([true, true])
    await forward()
    expect(at()).toBe("all")
    await act(async () => root.unmount())
  })

  it("[WINDOWTRAIL-002|test|page-ahead-closed] disables Forward as soon as the web page ahead is closed", async () => {
    const { store, root, run, open } = await render()
    await run(() => store.dispatch(showProject("desktop")))
    await open({ kind: "browser", url: "https://example.com" })
    const page = tabsOf(store.getState().issues.places, "desktop").front
    await back()
    expect(enabled()).toEqual([true, true])
    await run(() => store.dispatch(closeTab("desktop", page)))
    expect(enabled()).toEqual([true, false])
    await act(async () => root.unmount())
  })

  it("[WINDOWTRAIL-004|test|task-of-an-app-project] returns to a task of a project that an app holds", async () => {
    const { store, root, run, at } = await render()
    await run(() =>
      store.dispatch(
        issuesActions.appsListed({
          apps: [{ appId: "board", project: "desktop", keepsChats: true }],
        }),
      ),
    )
    await run(() =>
      store.dispatch(issuesActions.allPageShown({ project: "desktop", issueId: "one" })),
    )
    await run(() => store.dispatch(issuesActions.projectsListShown()))
    await back()
    expect(at()).toBe("page")
    await act(async () => root.unmount())
  })

  it("[WINDOWTRAIL-004|test|chat-of-a-closed-space] opens a chat again whose space was closed", async () => {
    const { store, root, run, at } = await render(DEFAULT_CHANNEL_ID)
    const space = "~general/one"
    await run(() => store.dispatch(showProject(space)))
    await run(() => {
      store.dispatch(issuesActions.newTabAdded({ project: space }))
      const tab = tabsOf(store.getState().issues.places, space).front
      store.dispatch(chooseInNewTab(space, tab, { kind: "chat", sessionId: "loose" }))
    })
    await run(() => store.dispatch(issuesActions.projectsListShown()))
    await run(() => store.dispatch(issuesActions.spaceClosed({ space })))
    await back()
    expect([at(), selectFocusedSessionId(store.getState())]).toEqual(["panes", "loose"])
    await act(async () => root.unmount())
  })

  it("[WINDOWTRAIL-002|test|another-workspace] passes over the chats and projects of the workspace that was left, until it is back", async () => {
    const { store, root, run, at } = await render(DEFAULT_CHANNEL_ID)
    const space = "~general/one"
    const enter = (gatewayId: string) =>
      run(() =>
        store.dispatch(
          workspaceActions.activeWorkspaceChanged({
            gatewayId,
            organizationGatewayIds: ["org"],
          }),
        ),
      )
    await run(() => store.dispatch(showProject("desktop")))
    await run(() => store.dispatch(showProject(space)))
    await run(() => {
      store.dispatch(issuesActions.newTabAdded({ project: space }))
      const tab = tabsOf(store.getState().issues.places, space).front
      store.dispatch(chooseInNewTab(space, tab, { kind: "chat", sessionId: "loose" }))
    })
    await run(() => store.dispatch(issuesActions.projectsListShown()))
    expect(enabled()).toEqual([true, false])
    await enter("org")
    const seen = [at()]
    while (enabled()[0]) {
      await back()
      seen.push(at())
    }
    expect(seen).not.toContain("desktop/lead")
    expect(seen).not.toContain(`${space}/${chatTabId("loose")}`)
    await enter("local")
    const again = []
    while (enabled()[1]) {
      await forward()
      again.push(at())
    }
    expect(again).toContain("desktop/lead")
    expect(again).toContain(`${space}/${chatTabId("loose")}`)
    await act(async () => root.unmount())
  })

  it("[WINDOWTRAIL-002|test|same-chat-in-its-own-tab] needs one press after a tab was dragged out to its own space", async () => {
    const { store, root, run, open, at } = await render()
    await run(() => store.dispatch(showProject("desktop")))
    await open({ kind: "chat", sessionId: "b" })
    await run(() => store.dispatch(spinOffTab("desktop", chatTabId("b"))))
    expect(at()).not.toBe(`desktop/${chatTabId("b")}`)
    await back()
    expect(at()).toBe("desktop/lead")
    await forward()
    expect(selectFocusedSessionId(store.getState())).toBe("b")
    await act(async () => root.unmount())
  })

  it("[WINDOWTRAIL-001|test|widget-over-the-window] returns from a widget over the window to the tab under it", async () => {
    const { store, root, run, open, at } = await render()
    const widget = { plugin: "charts", id: "one" }
    await run(() => store.dispatch(showProject("desktop")))
    await open({ kind: "chat", sessionId: "a" })
    await run(() => store.dispatch(showContent({ content: { widget } })))
    await back()
    expect([at(), store.getState().workspace.content]).toEqual([
      `desktop/${chatTabId("a")}`,
      "panes",
    ])
    await forward()
    expect(store.getState().workspace.content).toEqual({ widget })
    await act(async () => root.unmount())
  })

  it("[WINDOWTRAIL-001|test|home-without-a-coordinator] counts each chat at the home of a project without a coordinator", async () => {
    const { store, root, run, at } = await render()
    const front = () => `${at()} ${selectFocusedSessionId(store.getState())}`
    await run(() => store.dispatch(showProject("desktop")))
    const first = selectFocusedSessionId(store.getState())
    const others = ["a", "b", "c"].filter((id) => id !== first)
    for (const sessionId of others)
      await run(() => store.dispatch(openSession({ sessionId })))
    await run(() => store.dispatch(issuesActions.projectsListShown()))
    const seen = []
    while (enabled()[0]) {
      await back()
      seen.push(front())
    }
    const chats = [first, ...others].map((id) => `desktop/lead ${id}`)
    expect(seen.slice(0, 3)).toEqual([...chats].reverse())
    expect(at()).toBe("all")
    const again = []
    while (enabled()[1]) {
      await forward()
      again.push(front())
    }
    expect(again.slice(0, 3)).toEqual(chats)
    expect(at()).toBe("projects")
    await act(async () => root.unmount())
  })

  it("[WINDOWTRAIL-003|test|closed-tab-lands-at-home] keeps the way forward when a closed chat comes back at the home", async () => {
    const { store, root, run, open } = await render()
    const front = () => selectFocusedSessionId(store.getState())
    await run(() => store.dispatch(showProject("desktop")))
    const first = front()
    await open({ kind: "chat", sessionId: "b" })
    await run(() => store.dispatch(showLead("desktop")))
    await run(() => store.dispatch(openSession({ sessionId: first ?? "" })))
    await run(() => store.dispatch(closeTab("desktop", chatTabId("b"))))
    await back()
    expect(front()).toBe("b")
    await forward()
    expect(front()).toBe(first)
    await act(async () => root.unmount())
  })

  it("[WINDOWTRAIL-002|test|deleted-chat-at-home] passes over a deleted chat of a home without a coordinator", async () => {
    const { store, root, run, at, chatGoes } = await render()
    await run(() => store.dispatch(showProject("desktop")))
    const first = selectFocusedSessionId(store.getState())
    await run(() => store.dispatch(openSession({ sessionId: "b" })))
    await run(() => store.dispatch(issuesActions.projectsListShown()))
    await chatGoes("b")
    await back()
    expect([at(), selectFocusedSessionId(store.getState())]).toEqual([
      "desktop/lead",
      first,
    ])
    await back()
    expect(at()).toBe("all")
    await act(async () => root.unmount())
  })

  it("[WINDOWTRAIL-002|test|same-chat-at-home] counts a chat once when it is at the home and in a tab", async () => {
    const { store, root, run, open, at } = await render()
    await run(() => store.dispatch(showProject("desktop")))
    const sessionId = selectFocusedSessionId(store.getState()) ?? ""
    await open({ kind: "chat", sessionId })
    expect(at()).toBe(`desktop/${chatTabId(sessionId)}`)
    await run(() => store.dispatch(showLead("desktop")))
    expect([at(), selectFocusedSessionId(store.getState())]).toEqual([
      "desktop/lead",
      sessionId,
    ])
    await back()
    expect(at()).toBe("all")
    await act(async () => root.unmount())
  })

  it.each([
    ["chat", openBeside({ sessionId: "loose" })],
    ["terminal", openTerminalBeside({ terminalId: looseTerminal.id })],
  ])(
    "[WINDOWTRAIL-001|test|split-at-home] keeps a split with a %s of no project at a home without a coordinator as one step",
    async (_, beside) => {
      const { store, root, run, at } = await render(DEFAULT_CHANNEL_ID)
      const slow = (step: () => void) =>
        act(async () => {
          step()
          await new Promise((resolve) => setTimeout(resolve, 40))
        })
      await run(() => store.dispatch(showProject("desktop")))
      await run(() =>
        store.dispatch(
          workspaceActions.terminalsListed({
            terminals: { [looseTerminal.id]: looseTerminal },
          }),
        ),
      )
      await slow(() => store.dispatch(beside))
      const panes = store.getState().workspace.panes
      const keys = panes ? panesOf(panes).map(({ key }) => key) : []
      expect([at(), keys.length]).toEqual(["desktop/lead", 2])
      for (const pane of [...keys, ...keys, keys[0]])
        await slow(() => store.dispatch(focusPane({ pane })))
      await back()
      expect(at()).toBe("all")
      await forward()
      expect([at(), shownIn(store.getState().workspace.panes).length]).toEqual([
        "desktop/lead",
        2,
      ])
      await act(async () => root.unmount())
    },
  )

  it("[WINDOWTRAIL-001|test|widget-over-a-home] keeps the step of a coordinator and of the library under a widget", async () => {
    const { store, root, run, at } = await render(undefined, "d")
    const cover = (id: string) =>
      run(() =>
        store.dispatch(showContent({ content: { widget: { plugin: "charts", id } } })),
      )
    await run(() => store.dispatch(showProject("gateway")))
    expect(leadOf(store.getState().workspace, "gateway")).toBeDefined()
    await cover("one")
    await run(() => store.dispatch(showLibrary()))
    await cover("two")
    const seen = []
    while (enabled()[0]) {
      await back()
      const { content } = store.getState().workspace
      seen.push(typeof content === "object" ? content.widget.id : at())
    }
    expect(seen).toEqual(["~library/lead", "one", "gateway/lead", "all"])
    await act(async () => root.unmount())
  })

  it("[WINDOWTRAIL-002|test|chat-beside-a-page] passes over a chat that is on screen beside a web page", async () => {
    const { store, root, run, open, at } = await render(DEFAULT_CHANNEL_ID)
    await run(() => store.dispatch(showProject("desktop")))
    await open({ kind: "browser", url: "https://example.com" })
    const page = tabsOf(store.getState().issues.places, "desktop").front
    await run(() => store.dispatch(openSession({ sessionId: "loose" })))
    expect(at()).toBe("panes")
    await run(() => store.dispatch(selectTab("desktop", page)))
    await run(() => store.dispatch(openBeside({ sessionId: "loose" })))
    expect(at()).toBe(`desktop/${page}`)
    expect(shownIn(store.getState().workspace.panes)).toContain("loose")
    await back()
    expect(at()).toBe("desktop/lead")
    await act(async () => root.unmount())
  })

  it("[WINDOWTRAIL-002|test|own-tab-beside-a-page] passes over a chat's own tab while a web page has it beside", async () => {
    const { store, root, run, open, at } = await render(DEFAULT_CHANNEL_ID)
    await run(() => store.dispatch(showProject("desktop")))
    await open({ kind: "chat", sessionId: "a" })
    const chat = `desktop/${chatTabId("a")}`
    expect(at()).toBe(chat)
    await open({ kind: "browser", url: "https://example.com" })
    const page = at()
    await run(() => store.dispatch(openBeside({ sessionId: "a" })))
    expect(at()).toBe(page)
    expect(shownIn(store.getState().workspace.panes)).toContain("a")
    await back()
    expect(at()).toBe("all")
    await forward()
    expect(at()).toBe(chat)
    await act(async () => root.unmount())
  })

  it("[WINDOWTRAIL-001|test|peeked-chat] keeps the step of a chat that a list draws for a while", async () => {
    const { store, root, run, at } = await render(DEFAULT_CHANNEL_ID)
    const space = "~general/one"
    await run(() => store.dispatch(showProject(space)))
    await run(() => {
      store.dispatch(issuesActions.newTabAdded({ project: space }))
      const tab = tabsOf(store.getState().issues.places, space).front
      store.dispatch(chooseInNewTab(space, tab, { kind: "chats" }))
    })
    await run(() => store.dispatch(peekChat(space, "loose")))
    expect(selectFocusedSessionId(store.getState())).toBe("loose")
    await run(() => store.dispatch(issuesActions.projectsListShown()))
    await run(() => store.dispatch(openSession({ sessionId: "loose" })))
    expect(at()).toBe("panes")
    await run(() => store.dispatch(selectTab(space, "chats")))
    expect(selectFocusedSessionId(store.getState())).toBe("loose")
    await run(() => store.dispatch(peekChat(space, null)))
    await back()
    expect([at(), selectFocusedSessionId(store.getState())]).toEqual(["panes", "loose"])
    await act(async () => root.unmount())
  })
})
