// @vitest-environment jsdom
import { act } from "react"
import { createRoot } from "react-dom/client"
import { Provider } from "react-redux"
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest"
import { ClockProvider } from "../../../clock"
import { ClipboardProvider } from "../../../conversation"
import { isMac } from "../../adapters/platform"
import { chordEvent } from "../../model/keyboard"
import { makeDesktopStore } from "../../store"
import { createToasts, Toaster, ToastsProvider } from "../../toasts"
import { loadWorkspace, terminalsListed } from "../../workspace/adapters/store/commands"
import type { TerminalSource, TerminalView } from "../../workspace/application/ports"
import { createQuestionFlights } from "../../workspace/application/question-flights"
import {
  TERMINAL_OPEN_FAILED_TITLE,
  TerminalOpenError,
  terminalOpenFailureWords,
  type TerminalEntry,
} from "../../workspace/model/terminal"
import {
  fakeSource,
  keptFilter,
  listCatalog,
  roomyGrid,
  settle,
  testIndex,
  silentChatActs,
} from "../../workspace/testing"
import { DecisionAnswersProvider } from "../../workspace/ui/decisions/decision-answers"
import { workspaceShortcuts } from "../../workspace/ui/layouts/shortcuts"
import type { ShortcutCommand } from "../../workspace/ui/workspace-frame"
import { TerminalSourceProvider } from "../../workspace/ui/terminals/terminal-source"
import { inMemoryIssues } from "../adapters/in-memory/in-memory-issues"
import {
  issuesActions,
  selectIssuesShown,
  selectProjectTabs,
} from "../adapters/store/issues-store"
import {
  chooseInNewTab,
  selectTab,
  showProject,
} from "../adapters/store/project-tabs-commands"
import { generalSpaceOf } from "../model/general-tabs"
import { terminalTabId } from "../model/project-tabs"
import { IssuesProvider } from "./issues-context"
import { IssuesLayout } from "./issues-layout"
import { KeptPagesProvider } from "./kept-pages"
import { ProjectPage } from "./project-page"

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

const timers = {
  now: () => 1_700_000_000_000,
  elapsed: () => 0,
  after: () => () => undefined,
}
const termId = (n: number) => `t_${n.toString(16).padStart(32, "0")}`

const shellEntry = (
  n: number,
  channelId: string,
  title: string,
  agent?: string,
): TerminalEntry => ({
  id: termId(n),
  title,
  kind: "shell",
  channelId,
  requestId: `req-${n}`,
  folder: "/tmp/project",
  shell: "/bin/zsh",
  runsOn: "here",
  startedAtMs: 1_000 + n,
  state: "running",
  ...(agent
    ? {
        programStatus: {
          state: "working",
          app: agent,
          updatedAtMs: 1_000 + n,
        },
      }
    : {}),
})

function stubTerminalSource(
  open: TerminalSource["open"],
  close: TerminalSource["close"] = async () => {},
): TerminalSource {
  return {
    follow(onList) {
      onList([])
      return () => {}
    },
    open,
    view: () =>
      ({
        subscribe: () => () => {},
        fit: () => {},
        focus: () => {},
        input: () => {},
        history: () => {},
        release: () => {},
      }) as unknown as TerminalView,
    input: () => {},
    close,
    rename: async () => {},
  }
}

async function mountProjectPage(terminalSource?: TerminalSource) {
  let next = 0
  const store = makeDesktopStore({
    workspace: fakeSource(testIndex()),
    terminals: terminalSource,
    now: () => 1000,
    newId: () => `id-${++next}`,
    measure: () => roomyGrid,
    overviewFilter: keptFilter(),
    questionFlights: createQuestionFlights(),
    chatActs: silentChatActs,
  })
  await store.dispatch(loadWorkspace())
  await settle()
  store.dispatch(showProject("desktop"))
  const toasts = createToasts(timers)
  const issues = inMemoryIssues()
  const root = createRoot(host)
  await act(async () => {
    root.render(
      <ClockProvider now={timers.now} elapsed={timers.elapsed}>
        <ToastsProvider toasts={toasts}>
          <Provider store={store}>
            <TerminalSourceProvider source={terminalSource}>
              <IssuesProvider
                source={{ gateway: (id) => (id === "local" ? issues : undefined) }}
                timers={timers}
                newId={() => `issue-${++next}`}
              >
                <KeptPagesProvider>
                  <ProjectPage
                    project="desktop"
                    panes={<div data-testid="pane-slot">panes</div>}
                  />
                </KeptPagesProvider>
                <Toaster />
              </IssuesProvider>
            </TerminalSourceProvider>
          </Provider>
        </ToastsProvider>
      </ClockProvider>,
    )
    await settle()
  })
  return { store, root, toasts }
}

async function mountWindow(
  terminalSource: TerminalSource,
  source = fakeSource(testIndex()),
) {
  let next = 0
  const store = makeDesktopStore({
    workspace: source,
    terminals: terminalSource,
    now: () => 1000,
    newId: () => `id-${++next}`,
    measure: () => roomyGrid,
    overviewFilter: keptFilter(),
    questionFlights: createQuestionFlights(),
    chatActs: silentChatActs,
  })
  listCatalog(store)
  await store.dispatch(loadWorkspace())
  await settle()
  const toasts = createToasts(timers)
  const issues = inMemoryIssues()
  const root = createRoot(host)
  await act(async () => {
    root.render(
      <ClockProvider now={timers.now} elapsed={timers.elapsed}>
        <ClipboardProvider write={async () => {}}>
          <ToastsProvider toasts={toasts}>
            <Provider store={store}>
              <DecisionAnswersProvider>
                <TerminalSourceProvider source={terminalSource}>
                  <IssuesProvider
                    source={{
                      gateway: (id) => (id === "local" ? issues : undefined),
                    }}
                    timers={timers}
                    newId={() => `issue-${++next}`}
                  >
                    <div data-surface="window">
                      <IssuesLayout hostKind="browser" browserSurface />
                      <Toaster />
                    </div>
                  </IssuesProvider>
                </TerminalSourceProvider>
              </DecisionAnswersProvider>
            </Provider>
          </ToastsProvider>
        </ClipboardProvider>
      </ClockProvider>,
    )
    await settle()
  })
  return { store, root }
}

async function pressDigit(digit: number) {
  const event = new KeyboardEvent("keydown", {
    ...chordEvent({ code: `Digit${digit}`, command: true }, isMac),
    bubbles: true,
    cancelable: true,
  })
  await act(async () => {
    window.dispatchEvent(event)
    await settle()
  })
  return event
}

async function press(command: ShortcutCommand) {
  const binding = workspaceShortcuts.find((each) => each.command === command)
  if (!binding) throw new Error(`missing ${command} shortcut`)
  await act(async () => {
    window.dispatchEvent(
      new KeyboardEvent("keydown", {
        ...chordEvent(binding.chord, isMac),
        bubbles: true,
        cancelable: true,
      }),
    )
    await settle()
  })
}

describe("ProjectPage terminal tabs and NewTab terminal tile", () => {
  it("opens a terminal tab from the NewTab Terminal tile and removes the New tab", async () => {
    const entry = shellEntry(1, "desktop", "dev-shell", "claude")
    const open = vi.fn<TerminalSource["open"]>(async () => entry)
    const { store, root } = await mountProjectPage(stubTerminalSource(open))
    try {
      await act(async () => {
        store.dispatch(issuesActions.newTabAdded({ project: "desktop" }))
        await settle()
      })
      const tile = [
        ...host.querySelectorAll<HTMLButtonElement>(".project-new-tab-tile"),
      ].find((button) => button.textContent?.includes("Terminal"))
      expect(tile).toBeDefined()
      await act(async () => {
        tile?.click()
        await settle()
      })
      expect(open).toHaveBeenCalledWith(
        expect.objectContaining({ channelId: "desktop", kind: "shell" }),
        expect.any(String),
        expect.any(Object),
      )
      const tabs = selectProjectTabs(store.getState(), "desktop")
      expect(tabs.front).toBe(terminalTabId(entry.id))
      expect(tabs.tabs.some((tab) => tab.kind === "new")).toBe(false)
      const tabButton = host.querySelector<HTMLElement>(
        `[role="tab"][data-tab="${CSS.escape(terminalTabId(entry.id))}"]`,
      )
      expect(tabButton?.textContent).toContain("dev-shell")
      expect(host.querySelector('[data-testid="pane-slot"]')).not.toBeNull()
    } finally {
      await act(async () => root.unmount())
    }
  })

  it("keeps the New tab open and raises the failure toast when opening a terminal fails", async () => {
    const open = vi.fn<TerminalSource["open"]>(async () => {
      throw new TerminalOpenError("folder-missing")
    })
    const { store, root } = await mountProjectPage(stubTerminalSource(open))
    try {
      await act(async () => {
        store.dispatch(issuesActions.newTabAdded({ project: "desktop" }))
        await settle()
      })
      const tile = [
        ...host.querySelectorAll<HTMLButtonElement>(".project-new-tab-tile"),
      ].find((button) => button.textContent?.includes("Terminal"))
      expect(tile).toBeDefined()
      await act(async () => {
        tile?.click()
        await settle()
      })
      const tabs = selectProjectTabs(store.getState(), "desktop")
      expect(tabs.tabs.some((tab) => tab.kind === "new")).toBe(true)
      expect(tabs.front.startsWith("new:")).toBe(true)
      const toast = host.querySelector<HTMLElement>("[data-toast]")
      expect(toast?.textContent).toContain(TERMINAL_OPEN_FAILED_TITLE)
      expect(toast?.textContent).toContain(terminalOpenFailureWords["folder-missing"])
    } finally {
      await act(async () => root.unmount())
    }
  })

  it("hides the Terminal tile when no terminal source is mounted and searches open project terminals", async () => {
    const { store, root } = await mountProjectPage(undefined)
    try {
      const entry = shellEntry(2, "desktop", "build-watch")
      await act(async () => {
        store.dispatch(terminalsListed({ terminals: { [entry.id]: entry } }))
        store.dispatch(issuesActions.newTabAdded({ project: "desktop" }))
        await settle()
      })
      const tile = [
        ...host.querySelectorAll<HTMLButtonElement>(".project-new-tab-tile"),
      ].find((button) => button.textContent?.includes("Terminal"))
      expect(tile).toBeUndefined()
      const newTab = selectProjectTabs(store.getState(), "desktop").front
      await act(async () => {
        store.dispatch(
          issuesActions.newTabTyped({
            project: "desktop",
            tab: newTab,
            query: "build-watch",
          }),
        )
        await settle()
      })
      const option = host.querySelector<HTMLElement>('[data-row="terminal"]')
      expect(option?.textContent).toContain("build-watch")
      await act(async () => {
        option?.click()
        await settle()
      })
      expect(selectProjectTabs(store.getState(), "desktop").front).toBe(
        terminalTabId(termId(2)),
      )
    } finally {
      await act(async () => root.unmount())
    }
  })

  it("ignores repeat clicks on the NewTab Terminal tile while an open is in flight", async () => {
    const pending: Array<{
      resolve: (entry: TerminalEntry) => void
      reject: (error: unknown) => void
    }> = []
    const open = vi.fn<TerminalSource["open"]>(
      () =>
        new Promise<TerminalEntry>((resolve, reject) => {
          pending.push({ resolve, reject })
        }),
    )
    const { store, root } = await mountProjectPage(stubTerminalSource(open))
    try {
      await act(async () => {
        store.dispatch(issuesActions.newTabAdded({ project: "desktop" }))
        await settle()
      })
      const tile = [
        ...host.querySelectorAll<HTMLButtonElement>(".project-new-tab-tile"),
      ].find((button) => button.textContent?.includes("Terminal"))
      expect(tile).toBeDefined()
      await act(async () => {
        tile?.click()
        tile?.click()
        await settle()
      })
      expect(open).toHaveBeenCalledTimes(1)
      expect(tile?.disabled).toBe(true)
      await act(async () => {
        pending[0]?.reject(new TerminalOpenError("start-failed"))
        await settle()
      })
      expect(tile?.disabled).toBe(false)
      await act(async () => {
        tile?.click()
        await settle()
      })
      expect(open).toHaveBeenCalledTimes(2)
    } finally {
      await act(async () => root.unmount())
    }
  })

  it("opens ⌘J in the active project when viewing a non-chat tab whose panes still hold another project", async () => {
    const entry = shellEntry(9, "gateway", "gw-shell")
    const open = vi.fn<TerminalSource["open"]>(async () => entry)
    const { store, root } = await mountWindow(stubTerminalSource(open))
    try {
      await act(async () => {
        store.dispatch(showProject("desktop"))
        store.dispatch(issuesActions.newTabAdded({ project: "gateway" }))
        const newTab = selectProjectTabs(store.getState(), "gateway").front
        store.dispatch(chooseInNewTab("gateway", newTab, { kind: "tasks" }))
        await settle()
      })
      expect(selectIssuesShown(store.getState())).toEqual({
        kind: "project",
        project: "gateway",
      })
      expect(selectProjectTabs(store.getState(), "gateway").front).toBe("tasks")
      await press("newTerminal")
      expect(open).toHaveBeenCalledWith(
        expect.objectContaining({ channelId: "gateway", kind: "shell" }),
        expect.any(String),
        expect.any(Object),
      )
      expect(selectIssuesShown(store.getState())).toEqual({
        kind: "project",
        project: "gateway",
      })
      expect(selectProjectTabs(store.getState(), "gateway").front).toBe(
        terminalTabId(entry.id),
      )
    } finally {
      await act(async () => root.unmount())
    }
  })

  it("[PROJ-020|test|number-key-picks-the-tab-in-that-place] goes to the tab a number names, in a project and in Recents", async () => {
    const loose = generalSpaceOf("one")
    const { store, root } = await mountWindow(stubTerminalSource(vi.fn()))
    const front = (space: string) => selectProjectTabs(store.getState(), space).front
    const drawn = () =>
      [...host.querySelectorAll<HTMLElement>(".project-tabs-list [data-tab]")].map(
        (tab) => tab.dataset.tab,
      )
    try {
      for (const space of ["desktop", loose]) {
        await act(async () => {
          store.dispatch(showProject(space))
          for (let tab = 0; tab < 9; tab += 1)
            store.dispatch(issuesActions.newTabAdded({ project: space }))
          await settle()
        })
        const tabs = drawn()
        expect(tabs).toHaveLength(space === loose ? 9 : 10)
        for (const digit of [9, 1, 5, 2, 8]) {
          const event = await pressDigit(digit)
          expect(event.defaultPrevented).toBe(true)
          expect(front(space)).toBe(tabs[digit - 1])
        }
      }
    } finally {
      await act(async () => root.unmount())
    }
  })

  it("[PROJ-020|test|number-with-no-tab-does-nothing] leaves the front tab and the panes alone past the last tab", async () => {
    const { store, root } = await mountWindow(stubTerminalSource(vi.fn()))
    const front = () => selectProjectTabs(store.getState(), "desktop").front
    try {
      await act(async () => {
        store.dispatch(showProject("desktop"))
        store.dispatch(issuesActions.newTabAdded({ project: "desktop" }))
        await settle()
      })
      const last = front()
      const { panes } = store.getState().workspace
      for (const digit of [3, 4, 9]) {
        expect((await pressDigit(digit)).defaultPrevented).toBe(true)
        expect(front()).toBe(last)
        expect(store.getState().workspace.panes).toBe(panes)
      }
    } finally {
      await act(async () => root.unmount())
    }
  })

  it("[PROJ-020|test|numbers-pick-panes-with-no-tabs] keeps the panes' numbers while no tabs are drawn", async () => {
    const { store, root } = await mountWindow(stubTerminalSource(vi.fn()))
    const focused = () => store.getState().workspace.panes?.focused
    try {
      const loose = generalSpaceOf("one")
      await act(async () => {
        store.dispatch(showProject(loose))
        store.dispatch(issuesActions.newTabAdded({ project: loose }))
        const { front } = selectProjectTabs(store.getState(), loose)
        store.dispatch(chooseInNewTab(loose, front, { kind: "chat", sessionId: "a" }))
        await settle()
      })
      await press("splitRight")
      expect(host.querySelector(".project-tabs-list")).toBeNull()
      const second = focused()
      await pressDigit(1)
      expect(focused()).not.toBe(second)
    } finally {
      await act(async () => root.unmount())
    }
  })

  it("[SPACE-005|test] files what a key opens beside loose tabs with no project", async () => {
    const loose = generalSpaceOf("one")
    const index = testIndex()
    const conversations = {
      id: "gateway-conversations",
      name: "No project",
      sectionId: "labs",
      private: false,
      topic: "",
    }
    const open = vi.fn<TerminalSource["open"]>(async () =>
      shellEntry(9, conversations.id, "shell"),
    )
    const { store, root } = await mountWindow(
      stubTerminalSource(open),
      fakeSource({ ...index, channels: [...index.channels, conversations] }),
    )
    try {
      await act(async () => {
        store.dispatch(showProject("gateway"))
        store.dispatch(showProject(loose))
        store.dispatch(issuesActions.newTabAdded({ project: loose }))
        const { front } = selectProjectTabs(store.getState(), loose)
        store.dispatch(chooseInNewTab(loose, front, { kind: "chat", sessionId: "a" }))
        await settle()
      })
      const before = Object.keys(store.getState().workspace.drafts)
      await press("splitRight")
      const { drafts } = store.getState().workspace
      const added = Object.keys(drafts).filter((id) => !before.includes(id))
      expect(added.map((id) => drafts[id].channelId)).toEqual([conversations.id])
      await press("newTerminal")
      expect(open.mock.calls.map(([asked]) => asked)).toEqual([
        { kind: "shell", channelId: conversations.id },
      ])
    } finally {
      await act(async () => root.unmount())
    }
  })

  it("closes an orphaned PTY and suppresses stale toasts when NewTab is abandoned before open settles", async () => {
    const pending: Array<{
      resolve: (entry: TerminalEntry) => void
      reject: (error: unknown) => void
    }> = []
    const close = vi.fn<TerminalSource["close"]>(async () => {})
    const open = vi.fn<TerminalSource["open"]>(
      () =>
        new Promise<TerminalEntry>((resolve, reject) => {
          pending.push({ resolve, reject })
        }),
    )
    const { store, root, toasts } = await mountProjectPage(
      stubTerminalSource(open, close),
    )
    try {
      await act(async () => {
        store.dispatch(issuesActions.newTabAdded({ project: "desktop" }))
        await settle()
      })
      const firstNewTab = selectProjectTabs(store.getState(), "desktop").front
      const terminalTile = [
        ...host.querySelectorAll<HTMLButtonElement>(".project-new-tab-tile"),
      ].find((button) => button.textContent?.includes("Terminal"))
      const newChatTile = [
        ...host.querySelectorAll<HTMLButtonElement>(".project-new-tab-tile"),
      ].find((button) => button.textContent?.includes("New chat"))
      await act(async () => {
        terminalTile?.click()
        await settle()
      })
      await act(async () => {
        newChatTile?.click()
        await settle()
      })
      const afterAbandon = selectProjectTabs(store.getState(), "desktop")
      expect(afterAbandon.front).not.toBe(firstNewTab)
      expect(afterAbandon.tabs.some((each) => each.id === firstNewTab)).toBe(false)
      const abandoned = shellEntry(12, "desktop", "abandoned-shell")
      await act(async () => {
        pending[0]?.resolve(abandoned)
        await settle()
      })
      expect(close).toHaveBeenCalledWith(abandoned.id)
      expect(selectProjectTabs(store.getState(), "desktop").front).toBe(
        afterAbandon.front,
      )
      expect(store.getState().workspace.terminals[abandoned.id]).toBeUndefined()

      await act(async () => {
        store.dispatch(issuesActions.newTabAdded({ project: "desktop" }))
        await settle()
      })
      const secondTerminalTile = [
        ...host.querySelectorAll<HTMLButtonElement>(".project-new-tab-tile"),
      ].find((button) => button.textContent?.includes("Terminal"))
      const tasksTile = [
        ...host.querySelectorAll<HTMLButtonElement>(".project-new-tab-tile"),
      ].find((button) => button.textContent?.includes("Tasks"))
      await act(async () => {
        secondTerminalTile?.click()
        await settle()
      })
      await act(async () => {
        tasksTile?.click()
        await settle()
      })
      await act(async () => {
        pending[1]?.reject(new TerminalOpenError("start-failed"))
        await settle()
      })
      expect(toasts.state().toasts).toEqual([])
    } finally {
      await act(async () => root.unmount())
    }
  })

  it("keeps NewTab's in-flight guard intact when Try again on the failure toast settles after a re-click", async () => {
    const pending: Array<{
      resolve: (entry: TerminalEntry) => void
      reject: (error: unknown) => void
    }> = []
    const open = vi.fn<TerminalSource["open"]>(
      () =>
        new Promise<TerminalEntry>((resolve, reject) => {
          pending.push({ resolve, reject })
        }),
    )
    const { store, root } = await mountProjectPage(stubTerminalSource(open))
    try {
      await act(async () => {
        store.dispatch(issuesActions.newTabAdded({ project: "desktop" }))
        await settle()
      })
      const tile = [
        ...host.querySelectorAll<HTMLButtonElement>(".project-new-tab-tile"),
      ].find((button) => button.textContent?.includes("Terminal"))
      await act(async () => {
        tile?.click()
        await settle()
      })
      await act(async () => {
        pending[0]?.reject(new TerminalOpenError("start-failed"))
        await settle()
      })
      expect(tile?.disabled).toBe(false)
      const retry = host.querySelector<HTMLButtonElement>("[data-toast-action='next']")
      expect(retry?.textContent).toBe("Try again")
      await act(async () => {
        retry?.click()
        await settle()
      })
      expect(open).toHaveBeenCalledTimes(2)
      await act(async () => {
        tile?.click()
        await settle()
      })
      expect(open).toHaveBeenCalledTimes(3)
      expect(tile?.disabled).toBe(true)
      await act(async () => {
        pending[1]?.reject(new TerminalOpenError("limit"))
        await settle()
      })
      expect(tile?.disabled).toBe(true)
      const recovered = shellEntry(15, "desktop", "recovered-shell")
      await act(async () => {
        pending[2]?.resolve(recovered)
        await settle()
      })
      expect(selectProjectTabs(store.getState(), "desktop").front).toBe(
        terminalTabId(recovered.id),
      )
    } finally {
      await act(async () => root.unmount())
    }
  })

  it("replaces a non-rightmost New tab in place when opening a terminal from NewTab", async () => {
    const entry = shellEntry(18, "desktop", "in-place-shell")
    const open = vi.fn<TerminalSource["open"]>(async () => entry)
    const { store, root } = await mountProjectPage(stubTerminalSource(open))
    try {
      await act(async () => {
        store.dispatch(issuesActions.newTabAdded({ project: "desktop" }))
        const firstNewTab = selectProjectTabs(store.getState(), "desktop").front
        store.dispatch(issuesActions.newTabAdded({ project: "desktop" }))
        const secondNewTab = selectProjectTabs(store.getState(), "desktop").front
        store.dispatch(chooseInNewTab("desktop", secondNewTab, { kind: "tasks" }))
        store.dispatch(selectTab("desktop", firstNewTab))
        await settle()
      })
      expect(
        selectProjectTabs(store.getState(), "desktop").tabs.map((each) => each.kind),
      ).toEqual(["new", "tasks"])
      const tile = [
        ...host.querySelectorAll<HTMLButtonElement>(".project-new-tab-tile"),
      ].find((button) => button.textContent?.includes("Terminal"))
      await act(async () => {
        tile?.click()
        await settle()
      })
      const after = selectProjectTabs(store.getState(), "desktop")
      expect(after.tabs.map((each) => each.id)).toEqual([
        terminalTabId(entry.id),
        "tasks",
      ])
      expect(after.front).toBe(terminalTabId(entry.id))
    } finally {
      await act(async () => root.unmount())
    }
  })

  it("cancels an in-flight NewTab open synchronously when switching tabs in the same turn before effects flush", async () => {
    const pending: Array<{
      resolve: (entry: TerminalEntry) => void
      reject: (error: unknown) => void
    }> = []
    const close = vi.fn<TerminalSource["close"]>(async () => {})
    const open = vi.fn<TerminalSource["open"]>(
      () =>
        new Promise<TerminalEntry>((resolve, reject) => {
          pending.push({ resolve, reject })
        }),
    )
    const { store, root, toasts } = await mountProjectPage(
      stubTerminalSource(open, close),
    )
    try {
      await act(async () => {
        store.dispatch(issuesActions.newTabAdded({ project: "desktop" }))
        const tasksNew = selectProjectTabs(store.getState(), "desktop").front
        store.dispatch(chooseInNewTab("desktop", tasksNew, { kind: "tasks" }))
        store.dispatch(issuesActions.newTabAdded({ project: "desktop" }))
        await settle()
      })
      const tile = [
        ...host.querySelectorAll<HTMLButtonElement>(".project-new-tab-tile"),
      ].find((button) => button.textContent?.includes("Terminal"))
      await act(async () => {
        tile?.click()
        await settle()
      })
      const orphaned = shellEntry(21, "desktop", "same-turn-shell")
      await act(async () => {
        store.dispatch(selectTab("desktop", "tasks"))
        pending[0]?.resolve(orphaned)
        await settle()
      })
      expect(close).toHaveBeenCalledWith(orphaned.id)
      expect(selectProjectTabs(store.getState(), "desktop").front).toBe("tasks")
      expect(store.getState().workspace.terminals[orphaned.id]).toBeUndefined()

      await act(async () => {
        store.dispatch(issuesActions.newTabAdded({ project: "desktop" }))
        await settle()
      })
      const secondTile = [
        ...host.querySelectorAll<HTMLButtonElement>(".project-new-tab-tile"),
      ].find((button) => button.textContent?.includes("Terminal"))
      await act(async () => {
        secondTile?.click()
        await settle()
      })
      await act(async () => {
        store.dispatch(selectTab("desktop", "tasks"))
        pending[1]?.reject(new TerminalOpenError("start-failed"))
        await settle()
      })
      expect(selectProjectTabs(store.getState(), "desktop").front).toBe("tasks")
      expect(toasts.state().toasts).toEqual([])
    } finally {
      await act(async () => root.unmount())
    }
  })

  it("clears a prior terminal-open failure toast once NewTab succeeds even though show unmounts NewTab", async () => {
    let attempts = 0
    const recovered = shellEntry(22, "desktop", "recovered-newtab")
    const open = vi.fn<TerminalSource["open"]>(async () => {
      attempts += 1
      if (attempts === 1) throw new TerminalOpenError("start-failed")
      return recovered
    })
    const { store, root, toasts } = await mountProjectPage(stubTerminalSource(open))
    try {
      await act(async () => {
        store.dispatch(issuesActions.newTabAdded({ project: "desktop" }))
        await settle()
      })
      const tile = [
        ...host.querySelectorAll<HTMLButtonElement>(".project-new-tab-tile"),
      ].find((button) => button.textContent?.includes("Terminal"))
      await act(async () => {
        tile?.click()
        await settle()
      })
      expect(toasts.state().toasts).toMatchObject([{ key: "terminal-open:start-failed" }])
      await act(async () => {
        tile?.click()
        await settle()
      })
      expect(selectProjectTabs(store.getState(), "desktop").front).toBe(
        terminalTabId(recovered.id),
      )
      expect(toasts.state().toasts).toEqual([])
    } finally {
      await act(async () => root.unmount())
    }
  })
})
