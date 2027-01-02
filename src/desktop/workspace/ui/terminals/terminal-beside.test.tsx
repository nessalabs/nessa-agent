// @vitest-environment jsdom
import { act, useState } from "react"
import { createRoot } from "react-dom/client"
import { Provider } from "react-redux"
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest"
import { ClockProvider } from "../../../../clock"
import { isMac } from "../../../adapters/platform"
import { panesOf } from "../../../split-panes/model/pane-layout"
import { makeDesktopStore } from "../../../store"
import { DropdownMenu, DropdownMenuContent, DropdownMenuTrigger } from "../../../ui/menu"
import { createToasts, Toaster, ToastsProvider } from "../../../toasts"
import {
  focusPane,
  loadWorkspace,
  openBeside,
  terminalsListed,
} from "../../adapters/store/commands"
import { selectPanes } from "../../adapters/store/selectors"
import type { TerminalSource, TerminalView } from "../../application/ports"
import { createQuestionFlights } from "../../application/question-flights"
import { paneShowingItem } from "../../application/workspace-state"
import { paneItemKey, terminalItem } from "../../model/pane-item"
import {
  TERMINAL_OPEN_FAILED_TITLE,
  TerminalOpenError,
  terminalOpenFailureWords,
  type TerminalEntry,
} from "../../model/terminal"
import {
  fakeSource,
  keptFilter,
  settle,
  testIndex,
  testStore,
  silentChatActs,
} from "../../testing"
import { PaneMenuItems } from "../panes/pane-menu"
import { TerminalBranchRows, TerminalRows } from "./terminal-rows"
import { TerminalSourceProvider } from "./terminal-source"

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
  window.localStorage.removeItem("nessa.desktop.beside")
  host = document.createElement("div")
  document.body.append(host)
})

afterEach(() => {
  host.remove()
  window.localStorage.removeItem("nessa.desktop.beside")
})

const timers = {
  now: () => 1_700_000_000_000,
  elapsed: () => 0,
  after: () => () => undefined,
}
const termId = (n: number) => `t_${n.toString(16).padStart(32, "0")}`
const commandModifier = isMac ? { metaKey: true } : { ctrlKey: true }

const shellEntry = (n: number, channelId: string, title = "zsh"): TerminalEntry => ({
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
})

function stubTerminalSource(open: TerminalSource["open"]): TerminalSource {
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
    close: async () => {},
    rename: async () => {},
  }
}

function PaneMenuHarness({ pane, sessionId }: { pane: number; sessionId: string }) {
  const [open, setOpen] = useState(false)
  return (
    <DropdownMenu open={open} onOpenChange={setOpen}>
      <DropdownMenuTrigger asChild>
        <button type="button" data-menu-trigger="">
          More
        </button>
      </DropdownMenuTrigger>
      <DropdownMenuContent>
        <PaneMenuItems
          pane={pane}
          sessionId={sessionId}
          moves={false}
          onChooseHeaderPicture={() => undefined}
          onStartSideChat={() => {}}
        />
      </DropdownMenuContent>
    </DropdownMenu>
  )
}

describe("opening terminals beside chats", () => {
  it("opens a terminal beside the chat from PaneMenuItems when room fits, and shows a toast if opening fails after the menu unmounts", async () => {
    const entry = shellEntry(1, "desktop", "split-shell")
    let failNext = false
    const open = vi.fn<TerminalSource["open"]>(async () => {
      if (failNext) throw new TerminalOpenError("unavailable")
      return entry
    })
    const terminalSource = stubTerminalSource(open)
    let next = 0
    const store = makeDesktopStore({
      workspace: fakeSource(testIndex()),
      terminals: terminalSource,
      now: () => 1000,
      newId: () => `id-${++next}`,
      measure: () => ({ width: 1400, height: 900, spare: 240 }),
      overviewFilter: keptFilter(),
      questionFlights: createQuestionFlights(),
      chatActs: silentChatActs,
    })
    await store.dispatch(loadWorkspace())
    await settle()
    const initialPanes = selectPanes(store.getState())
    if (!initialPanes) throw new Error("expected initial panes")
    const focusedPane = initialPanes.focused
    const toasts = createToasts(timers)
    const root = createRoot(host)
    try {
      await act(async () => {
        root.render(
          <ClockProvider now={timers.now} elapsed={timers.elapsed}>
            <ToastsProvider toasts={toasts}>
              <Provider store={store}>
                <TerminalSourceProvider source={terminalSource}>
                  <PaneMenuHarness pane={focusedPane} sessionId="a" />
                  <Toaster />
                </TerminalSourceProvider>
              </Provider>
            </ToastsProvider>
          </ClockProvider>,
        )
        await settle()
      })
      const trigger = host.querySelector<HTMLButtonElement>("[data-menu-trigger]")
      if (!trigger) throw new Error("expected menu trigger")
      await act(async () => {
        trigger.focus()
        trigger.dispatchEvent(
          new KeyboardEvent("keydown", { key: "Enter", bubbles: true, cancelable: true }),
        )
        await settle()
      })
      const item = document.querySelector<HTMLElement>("[data-open-terminal-beside]")
      expect(item?.textContent).toContain("Open terminal beside")
      await act(async () => {
        item?.click()
        await settle()
      })
      const panes = selectPanes(store.getState())
      if (!panes) throw new Error("expected panes after opening terminal beside")
      expect(panesOf(panes).length).toBe(2)
      expect(paneShowingItem(panes, terminalItem(entry.id))).toBeDefined()
      expect(panesOf(panes).find((each) => each.key === focusedPane)?.item).not.toBe(
        paneItemKey(terminalItem(entry.id)),
      )

      failNext = true
      await act(async () => {
        trigger.focus()
        trigger.dispatchEvent(
          new KeyboardEvent("keydown", { key: "Enter", bubbles: true, cancelable: true }),
        )
        await settle()
      })
      const secondItem = document.querySelector<HTMLElement>(
        "[data-open-terminal-beside]",
      )
      expect(secondItem).not.toBeNull()
      await act(async () => {
        secondItem?.click()
        await settle()
      })
      const toast = host.querySelector<HTMLElement>("[data-toast]")
      expect(toast?.textContent).toContain(TERMINAL_OPEN_FAILED_TITLE)
      expect(toast?.textContent).toContain(terminalOpenFailureWords.unavailable)
    } finally {
      await act(async () => root.unmount())
    }
  })

  it("opens terminal rows beside on command-click and in place on plain click", async () => {
    window.localStorage.setItem("nessa.desktop.beside", "on")
    const store = testStore(fakeSource(testIndex()), () => ({
      width: 1400,
      height: 900,
      spare: 240,
    }))
    await store.dispatch(loadWorkspace())
    await settle()
    const first = shellEntry(1, "desktop", "shell-one")
    const second = shellEntry(2, "desktop", "shell-two")
    store.dispatch(
      terminalsListed({ terminals: { [first.id]: first, [second.id]: second } }),
    )
    const root = createRoot(host)
    try {
      await act(async () => {
        root.render(
          <ClockProvider now={timers.now} elapsed={timers.elapsed}>
            <Provider store={store}>
              <TerminalRows channelId="desktop" />
              <ul>
                <TerminalBranchRows channelId="desktop" />
              </ul>
            </Provider>
          </ClockProvider>,
        )
        await settle()
      })
      const listRow = host.querySelector<HTMLElement>(
        `.workspace-terminal-row[data-terminal-row="${first.id}"]`,
      )
      if (!listRow) throw new Error("expected terminal list row")
      await act(async () => {
        listRow.dispatchEvent(
          new MouseEvent("click", {
            bubbles: true,
            cancelable: true,
            ...commandModifier,
          }),
        )
        await settle()
      })
      const afterSplit = selectPanes(store.getState())
      if (!afterSplit) throw new Error("expected panes after first split")
      expect(panesOf(afterSplit).length).toBe(2)
      expect(paneShowingItem(afterSplit, terminalItem(first.id))).toBeDefined()

      const branchRow = host.querySelector<HTMLElement>(
        `.workspace-terminal-branch-row[data-terminal-row="${second.id}"]`,
      )
      if (!branchRow) throw new Error("expected terminal branch row")
      await act(async () => {
        branchRow.dispatchEvent(
          new MouseEvent("click", {
            bubbles: true,
            cancelable: true,
            ...commandModifier,
          }),
        )
        await settle()
      })
      const afterSecondSplit = selectPanes(store.getState())
      if (!afterSecondSplit) throw new Error("expected panes after second split")
      expect(panesOf(afterSecondSplit).length).toBe(3)
      expect(paneShowingItem(afterSecondSplit, terminalItem(second.id))).toBeDefined()

      await act(async () => {
        listRow.click()
        await settle()
      })
      const afterPlain = selectPanes(store.getState())
      if (!afterPlain) throw new Error("expected panes after plain click")
      expect(panesOf(afterPlain).length).toBe(3)
    } finally {
      await act(async () => root.unmount())
    }
  })

  it("splits beside the clicked pane even if focus moves while terminals.open is in flight", async () => {
    const entry = shellEntry(3, "desktop", "targeted-shell")
    let resolveOpen: ((value: TerminalEntry) => void) | undefined
    const open = vi.fn<TerminalSource["open"]>(
      () =>
        new Promise<TerminalEntry>((resolve) => {
          resolveOpen = resolve
        }),
    )
    const terminalSource = stubTerminalSource(open)
    let next = 0
    const store = makeDesktopStore({
      workspace: fakeSource(testIndex()),
      terminals: terminalSource,
      now: () => 1000,
      newId: () => `id-${++next}`,
      measure: () => ({ width: 2000, height: 1200, spare: 240 }),
      overviewFilter: keptFilter(),
      questionFlights: createQuestionFlights(),
      chatActs: silentChatActs,
    })
    await store.dispatch(loadWorkspace())
    await settle()
    const firstPane = selectPanes(store.getState())?.focused
    if (firstPane === undefined) throw new Error("expected first pane")
    store.dispatch(openBeside({ sessionId: "b" }))
    const twoPanes = selectPanes(store.getState())
    if (!twoPanes) throw new Error("expected two panes")
    const secondPane = twoPanes.focused
    expect(secondPane).not.toBe(firstPane)
    const toasts = createToasts(timers)
    const root = createRoot(host)
    try {
      await act(async () => {
        root.render(
          <ClockProvider now={timers.now} elapsed={timers.elapsed}>
            <ToastsProvider toasts={toasts}>
              <Provider store={store}>
                <TerminalSourceProvider source={terminalSource}>
                  <PaneMenuHarness pane={firstPane} sessionId="a" />
                  <Toaster />
                </TerminalSourceProvider>
              </Provider>
            </ToastsProvider>
          </ClockProvider>,
        )
        await settle()
      })
      const trigger = host.querySelector<HTMLButtonElement>("[data-menu-trigger]")
      if (!trigger) throw new Error("expected menu trigger")
      await act(async () => {
        trigger.focus()
        trigger.dispatchEvent(
          new KeyboardEvent("keydown", { key: "Enter", bubbles: true, cancelable: true }),
        )
        await settle()
      })
      const item = document.querySelector<HTMLElement>("[data-open-terminal-beside]")
      await act(async () => {
        item?.click()
        await settle()
      })
      store.dispatch(focusPane({ pane: secondPane }))
      expect(selectPanes(store.getState())?.focused).toBe(secondPane)
      await act(async () => {
        resolveOpen?.(entry)
        await settle()
      })
      const after = selectPanes(store.getState())
      if (!after) throw new Error("expected panes after split")
      const ordered = panesOf(after)
      expect(ordered).toHaveLength(3)
      const firstIndex = ordered.findIndex((each) => each.key === firstPane)
      const termIndex = ordered.findIndex(
        (each) => each.item === paneItemKey(terminalItem(entry.id)),
      )
      expect(termIndex).toBe(firstIndex + 1)
    } finally {
      await act(async () => root.unmount())
    }
  })
})
