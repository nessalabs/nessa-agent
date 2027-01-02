// @vitest-environment jsdom
import { act, type ComponentType } from "react"
import { createRoot, type Root } from "react-dom/client"
import { Provider } from "react-redux"
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest"
import type { HostKind } from "../../../../host/features"
import { ClockProvider } from "../../../../clock"
import { ClipboardProvider } from "../../../../conversation"
import { isMac } from "../../../adapters/platform"
import { chordEvent } from "../../../model/keyboard"
import { makeDesktopStore } from "../../../store"
import { createToasts, Toaster, ToastsProvider } from "../../../toasts"
import type { TerminalSource, TerminalView } from "../../application/ports"
import { createQuestionFlights } from "../../application/question-flights"
import {
  loadWorkspace,
  terminalsListed,
  toggleChannel,
  toggleSessionList,
  toggleSidebar,
} from "../../adapters/store/commands"
import {
  selectChannelExpanded,
  selectPanes,
  selectSessionListOpen,
  selectSidebarOpen,
  selectView,
} from "../../adapters/store/selectors"
import { paneShowingItem } from "../../application/workspace-state"
import { terminalItem } from "../../model/pane-item"
import {
  TERMINAL_OPEN_FAILED_TITLE,
  TerminalOpenError,
  terminalOpenFailureKey,
  terminalOpenFailures,
  terminalOpenFailureWords,
  type TerminalEntry,
  type TerminalOpenFailure,
} from "../../model/terminal"
import {
  fakeSource,
  keptFilter,
  roomyGrid,
  settle,
  testIndex,
  silentChatActs,
} from "../../testing"
import { SessionsInSidebar } from "../layouts/sessions-in-sidebar"
import { workspaceShortcuts } from "../layouts/shortcuts"
import { ThreeColumns } from "../layouts/three-columns"
import { NewInChannelButton } from "./new-menu"
import { TerminalSourceProvider } from "./terminal-source"
import { useOpenTerminal } from "./use-open-terminal"
import { WorkspaceFrameProvider, type WorkspaceFrame } from "../workspace-frame"

let host: HTMLDivElement

beforeEach(() => {
  ;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true
  localStorage.setItem(
    "nessa.desktop.app-mode",
    JSON.stringify({ mode: "advanced", picks: {} }),
  )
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
  window.localStorage.removeItem("nessa.desktop.right-panel")
})

afterEach(() => {
  host.remove()
})

const shellEntry = (id: string, channelId: string): TerminalEntry => ({
  id,
  title: "zsh",
  kind: "shell",
  channelId,
  requestId: `req-${id}`,
  folder: "/tmp/project",
  shell: "/bin/zsh",
  runsOn: "here",
  startedAtMs: 1_000,
  state: "running",
})

function failingTerminals(
  open: TerminalSource["open"],
  listed: readonly TerminalEntry[] = [],
  close: TerminalSource["close"] = async () => {},
): TerminalSource {
  return {
    follow(onList) {
      onList(listed)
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

async function mountWorkspace(
  Layout: ComponentType<{ hostKind: HostKind; browserSurface: boolean }>,
  open: TerminalSource["open"],
  listed: readonly TerminalEntry[] = [],
) {
  let next = 0
  const close = vi.fn<TerminalSource["close"]>(async () => {})
  const terminals = failingTerminals(open, listed, close)
  const index = testIndex()
  const store = makeDesktopStore({
    workspace: fakeSource(index),
    now: () => 1_000,
    newId: () => `id-${++next}`,
    measure: () => roomyGrid,
    overviewFilter: keptFilter(),
    questionFlights: createQuestionFlights(),
    chatActs: silentChatActs,
    terminals,
  })
  await store.dispatch(loadWorkspace())
  if (listed.length > 0) {
    store.dispatch(
      terminalsListed({
        terminals: Object.fromEntries(listed.map((entry) => [entry.id, entry])),
      }),
    )
  }
  await settle()
  const toasts = createToasts({ now: () => 0, after: () => () => {} })
  const root: Root = createRoot(host)
  await act(async () => {
    root.render(
      <ClockProvider now={() => 1_000} elapsed={() => 0}>
        <ClipboardProvider write={async () => {}}>
          <Provider store={store}>
            <ToastsProvider toasts={toasts}>
              <TerminalSourceProvider source={terminals}>
                <div data-surface="window">
                  <Layout hostKind="browser" browserSurface />
                  <Toaster />
                </div>
              </TerminalSourceProvider>
            </ToastsProvider>
          </Provider>
        </ClipboardProvider>
      </ClockProvider>,
    )
  })
  await act(settle)
  const cleanup = async () => {
    await act(async () => root.unmount())
  }
  return { store, toasts, index, close, cleanup }
}

function pressShortcut(command: "newTerminal" | "switcher") {
  const binding = workspaceShortcuts.find((each) => each.command === command)
  if (!binding) throw new Error(`missing ${command} shortcut`)
  window.dispatchEvent(
    new KeyboardEvent("keydown", {
      ...chordEvent(binding.chord, isMac),
      bubbles: true,
      cancelable: true,
    }),
  )
}

async function clickNewTerminalInMenu() {
  const trigger = host.querySelector<HTMLButtonElement>(`button[aria-haspopup="menu"]`)
  if (!trigger) throw new Error("missing + menu trigger")
  await act(async () => {
    trigger.focus()
    trigger.dispatchEvent(
      new KeyboardEvent("keydown", { key: "Enter", bubbles: true, cancelable: true }),
    )
  })
  await act(settle)
  const item = document.querySelector<HTMLElement>("[data-new-terminal]")
  if (!item) throw new Error("missing New terminal menu item")
  await act(async () => {
    item.click()
  })
  await act(settle)
}

describe("terminal open failure feedback", () => {
  it("⌘J raises a toast with the shared sentence for every TerminalOpenFailure and logs nothing", async () => {
    let reason: TerminalOpenFailure = "unavailable"
    const mounted = await mountWorkspace(ThreeColumns, async () => {
      throw new TerminalOpenError(reason)
    })
    const warn = vi.spyOn(console, "warn").mockImplementation(() => {})
    try {
      for (const each of terminalOpenFailures) {
        reason = each
        await act(async () => pressShortcut("newTerminal"))
        await act(settle)
        const front = mounted.toasts.state().toasts.at(-1)
        expect(front).toMatchObject({
          key: terminalOpenFailureKey(each),
          title: TERMINAL_OPEN_FAILED_TITLE,
          body: terminalOpenFailureWords[each],
        })
        const toastText =
          host.querySelector(`[data-toast="${front?.id}"]`)?.textContent ?? ""
        expect(toastText).toContain(TERMINAL_OPEN_FAILED_TITLE)
        expect(toastText).toContain(terminalOpenFailureWords[each])
        if (front) await act(async () => mounted.toasts.close(front.id))
      }
      expect(warn).not.toHaveBeenCalled()
    } finally {
      warn.mockRestore()
      await mounted.cleanup()
    }
  })

  it("the + menu raises a toast with the shared sentence for every TerminalOpenFailure and logs nothing", async () => {
    let reason: TerminalOpenFailure = "unavailable"
    const terminals = failingTerminals(async () => {
      throw new TerminalOpenError(reason)
    })
    let next = 0
    const index = testIndex()
    const channelId = index.channels[0]?.id ?? "default"
    const store = makeDesktopStore({
      workspace: fakeSource(index),
      now: () => 1_000,
      newId: () => `id-${++next}`,
      measure: () => roomyGrid,
      overviewFilter: keptFilter(),
      questionFlights: createQuestionFlights(),
      chatActs: silentChatActs,
      terminals,
    })
    await store.dispatch(loadWorkspace())
    await settle()
    const toasts = createToasts({ now: () => 0, after: () => () => {} })
    const frame: WorkspaceFrame = {
      shortcut: () => undefined,
      openSwitcher: () => undefined,
      showRow: () => undefined,
      openChannelSettings: () => undefined,
      showTerminals: () => undefined,
    }
    const root = createRoot(host)
    await act(async () => {
      root.render(
        <ClipboardProvider write={async () => {}}>
          <Provider store={store}>
            <WorkspaceFrameProvider value={frame}>
              <ToastsProvider toasts={toasts}>
                <TerminalSourceProvider source={terminals}>
                  <NewInChannelButton channelId={channelId} label="New in channel" />
                  <Toaster />
                </TerminalSourceProvider>
              </ToastsProvider>
            </WorkspaceFrameProvider>
          </Provider>
        </ClipboardProvider>,
      )
    })
    await act(settle)
    const warn = vi.spyOn(console, "warn").mockImplementation(() => {})
    try {
      for (const each of terminalOpenFailures) {
        reason = each
        await clickNewTerminalInMenu()
        const front = toasts.state().toasts.at(-1)
        expect(front).toMatchObject({
          key: terminalOpenFailureKey(each),
          title: TERMINAL_OPEN_FAILED_TITLE,
          body: terminalOpenFailureWords[each],
        })
        const toastText =
          host.querySelector(`[data-toast="${front?.id}"]`)?.textContent ?? ""
        expect(toastText).toContain(TERMINAL_OPEN_FAILED_TITLE)
        expect(toastText).toContain(terminalOpenFailureWords[each])
        if (front) await act(async () => toasts.close(front.id))
      }
      expect(warn).not.toHaveBeenCalled()
    } finally {
      warn.mockRestore()
      await act(async () => root.unmount())
    }
  })

  it("the switcher raises the same toast for a failed New terminal pick and logs nothing", async () => {
    const mounted = await mountWorkspace(ThreeColumns, async () => {
      throw new TerminalOpenError("folder-missing")
    })
    const warn = vi.spyOn(console, "warn").mockImplementation(() => {})
    try {
      await act(async () => pressShortcut("switcher"))
      await act(settle)
      const option = Array.from(
        document.querySelectorAll<HTMLElement>('[role="option"]'),
      ).find((each) => (each.textContent ?? "").includes("New terminal in "))
      expect(option).toBeDefined()
      await act(async () => option?.click())
      await act(settle)
      expect(mounted.toasts.state().toasts).toMatchObject([
        {
          key: "terminal-open:folder-missing",
          title: TERMINAL_OPEN_FAILED_TITLE,
          body: terminalOpenFailureWords["folder-missing"],
        },
      ])
      expect(warn).not.toHaveBeenCalled()
    } finally {
      warn.mockRestore()
      await mounted.cleanup()
    }
  })

  it("reports a non-TerminalOpenError as unavailable, folds repeats by reason, and logs nothing", async () => {
    const mounted = await mountWorkspace(ThreeColumns, async () => {
      throw new Error("unexpected socket reset")
    })
    const warn = vi.spyOn(console, "warn").mockImplementation(() => {})
    try {
      await act(async () => pressShortcut("newTerminal"))
      await act(settle)
      await act(async () => pressShortcut("newTerminal"))
      await act(settle)
      expect(mounted.toasts.state().toasts).toHaveLength(1)
      expect(mounted.toasts.state().toasts[0]).toMatchObject({
        key: "terminal-open:unavailable",
        title: TERMINAL_OPEN_FAILED_TITLE,
        body: terminalOpenFailureWords.unavailable,
        repeats: 1,
      })
      expect(host.querySelector("[data-toast-action='next']")).toBeNull()
      expect(warn).not.toHaveBeenCalled()
    } finally {
      warn.mockRestore()
      await mounted.cleanup()
    }
  })

  it("offers Project settings for folder-missing and opens Where it runs", async () => {
    const mounted = await mountWorkspace(ThreeColumns, async () => {
      throw new TerminalOpenError("folder-missing")
    })
    try {
      await act(async () => pressShortcut("newTerminal"))
      await act(settle)
      const action = host.querySelector<HTMLButtonElement>("[data-toast-action='next']")
      expect(action?.textContent).toBe("Project settings")
      await act(async () => action?.click())
      await act(settle)
      await act(async () => {
        await new Promise((resolve) => setTimeout(resolve, 20))
      })
      const sheet = document.querySelector<HTMLElement>("[data-channel-settings]")
      expect(sheet).not.toBeNull()
      expect(sheet?.getAttribute("data-channel-settings-page")).toBe("general")
      expect(sheet?.querySelector("[data-channel-where]")).not.toBeNull()
      expect(mounted.toasts.state().toasts).toEqual([])
      await act(async () => {
        sheet?.dispatchEvent(
          new KeyboardEvent("keydown", { key: "Escape", bubbles: true }),
        )
      })
      await act(settle)
    } finally {
      await mounted.cleanup()
    }
  })

  it("offers Show terminals for limit and reveals the terminal list in ThreeColumns", async () => {
    const index = testIndex()
    const otherChannel = index.channels[1]?.id ?? index.channels[0]?.id ?? "default"
    const mounted = await mountWorkspace(ThreeColumns, async () => {
      throw new TerminalOpenError("limit")
    }, [shellEntry("t_1", otherChannel)])
    try {
      await act(async () => {
        mounted.store.dispatch(toggleSessionList({ open: false }))
      })
      expect(selectSessionListOpen(mounted.store.getState())).toBe(false)
      await act(async () => pressShortcut("newTerminal"))
      await act(settle)
      const action = host.querySelector<HTMLButtonElement>("[data-toast-action='next']")
      expect(action?.textContent).toBe("Show terminals")
      await act(async () => action?.click())
      await act(settle)
      expect(selectSessionListOpen(mounted.store.getState())).toBe(true)
      expect(selectView(mounted.store.getState()).channelId).toBe(otherChannel)
      expect(host.querySelector('[data-terminal-row="t_1"]')).not.toBeNull()
      expect(mounted.toasts.state().toasts).toEqual([])
    } finally {
      await mounted.cleanup()
    }
  })

  it("offers Show terminals for limit and expands the channel in SessionsInSidebar", async () => {
    const index = testIndex()
    const targetChannel = index.channels[0]?.id ?? "default"
    const mounted = await mountWorkspace(SessionsInSidebar, async () => {
      throw new TerminalOpenError("limit")
    }, [shellEntry("t_2", targetChannel)])
    try {
      await act(async () => {
        mounted.store.dispatch(toggleSidebar({ open: false }))
        mounted.store.dispatch(toggleChannel({ channelId: targetChannel, open: false }))
      })
      expect(selectSidebarOpen(mounted.store.getState())).toBe(false)
      expect(selectChannelExpanded(mounted.store.getState(), targetChannel)).toBe(false)
      await act(async () => pressShortcut("newTerminal"))
      await act(settle)
      const action = host.querySelector<HTMLButtonElement>("[data-toast-action='next']")
      expect(action?.textContent).toBe("Show terminals")
      await act(async () => action?.click())
      await act(settle)
      expect(selectSidebarOpen(mounted.store.getState())).toBe(true)
      expect(selectChannelExpanded(mounted.store.getState(), targetChannel)).toBe(true)
      expect(host.querySelector('[data-terminal-row="t_2"]')).not.toBeNull()
    } finally {
      await mounted.cleanup()
    }
  })

  it("offers Try again for start-failed and resolves the toast once opening succeeds", async () => {
    let attempts = 0
    const mounted = await mountWorkspace(ThreeColumns, async () => {
      attempts += 1
      if (attempts === 1) throw new TerminalOpenError("start-failed")
      return shellEntry("t_recovered", mounted.index.channels[0]?.id ?? "default")
    })
    try {
      await act(async () => pressShortcut("newTerminal"))
      await act(settle)
      expect(mounted.toasts.state().toasts).toHaveLength(1)
      const retry = host.querySelector<HTMLButtonElement>("[data-toast-action='next']")
      expect(retry?.textContent).toBe("Try again")
      await act(async () => retry?.click())
      await act(settle)
      expect(attempts).toBe(2)
      expect(mounted.toasts.state().toasts).toEqual([])
      expect(mounted.store.getState().workspace.terminals["t_recovered"]).toBeDefined()
    } finally {
      await mounted.cleanup()
    }
  })

  it("ignores a stale attempt that settles after a newer attempt and clears terminal toasts on layout unmount", async () => {
    const pending: Array<{
      resolve: (entry: TerminalEntry) => void
      reject: (error: unknown) => void
    }> = []
    const staleId = "t_00000000000000000000000000000009"
    const mounted = await mountWorkspace(
      ThreeColumns,
      () =>
        new Promise<TerminalEntry>((resolve, reject) => {
          pending.push({ resolve, reject })
        }),
    )
    try {
      await act(async () => pressShortcut("newTerminal"))
      await act(async () => pressShortcut("newTerminal"))
      expect(pending).toHaveLength(2)
      await act(async () => pending[1]?.reject(new TerminalOpenError("limit")))
      await act(settle)
      expect(mounted.toasts.state().toasts).toMatchObject([
        { key: "terminal-open:limit" },
      ])
      await act(async () =>
        pending[0]?.resolve(
          shellEntry(staleId, mounted.index.channels[0]?.id ?? "default"),
        ),
      )
      await act(settle)
      expect(mounted.toasts.state().toasts).toMatchObject([
        { key: "terminal-open:limit" },
      ])
      expect(mounted.close).toHaveBeenCalledWith(staleId)
      expect(mounted.store.getState().workspace.terminals[staleId]).toBeUndefined()
      const panes = selectPanes(mounted.store.getState())
      expect(
        panes ? paneShowingItem(panes, terminalItem(staleId)) : undefined,
      ).toBeUndefined()
    } finally {
      await mounted.cleanup()
    }
    expect(mounted.toasts.state().toasts).toEqual([])
  })

  it("falls back to Quick Switcher for Show terminals when listed shells belong only to removed channels", async () => {
    const mounted = await mountWorkspace(ThreeColumns, async () => {
      throw new TerminalOpenError("limit")
    }, [shellEntry("t_ghost", "removed-channel")])
    try {
      await act(async () => pressShortcut("newTerminal"))
      await act(settle)
      const action = host.querySelector<HTMLButtonElement>("[data-toast-action='next']")
      expect(action?.textContent).toBe("Show terminals")
      await act(async () => action?.click())
      await act(settle)
      expect(document.querySelector('[role="combobox"]')).not.toBeNull()
    } finally {
      await mounted.cleanup()
    }
  })

  it("still enforces latest-attempt-wins in standalone useOpenTerminal fallback without WorkspaceFrameProvider", async () => {
    const pending: Array<{
      resolve: (entry: TerminalEntry) => void
      reject: (error: unknown) => void
    }> = []
    const close = vi.fn<TerminalSource["close"]>(async () => {})
    const terminals = failingTerminals(
      () =>
        new Promise<TerminalEntry>((resolve, reject) => {
          pending.push({ resolve, reject })
        }),
      [],
      close,
    )
    let next = 0
    const store = makeDesktopStore({
      workspace: fakeSource(testIndex()),
      now: () => 1_000,
      newId: () => `id-${++next}`,
      measure: () => roomyGrid,
      overviewFilter: keptFilter(),
      questionFlights: createQuestionFlights(),
      chatActs: silentChatActs,
      terminals,
    })
    await store.dispatch(loadWorkspace())
    await settle()
    const toasts = createToasts({ now: () => 0, after: () => () => {} })
    function Trigger() {
      const open = useOpenTerminal()
      return (
        <button type="button" data-standalone-open="" onClick={() => open()}>
          Open
        </button>
      )
    }
    const root = createRoot(host)
    try {
      await act(async () => {
        root.render(
          <ClockProvider now={() => 1_000} elapsed={() => 0}>
            <ClipboardProvider write={async () => {}}>
              <Provider store={store}>
                <ToastsProvider toasts={toasts}>
                  <TerminalSourceProvider source={terminals}>
                    <Trigger />
                    <Toaster />
                  </TerminalSourceProvider>
                </ToastsProvider>
              </Provider>
            </ClipboardProvider>
          </ClockProvider>,
        )
        await settle()
      })
      const button = host.querySelector<HTMLButtonElement>("[data-standalone-open]")
      await act(async () => {
        button?.click()
        button?.click()
      })
      expect(pending).toHaveLength(2)
      await act(async () => pending[1]?.reject(new TerminalOpenError("limit")))
      await act(settle)
      const staleId = "t_0000000000000000000000000000000a"
      await act(async () => pending[0]?.resolve(shellEntry(staleId, "desktop")))
      await act(settle)
      expect(close).toHaveBeenCalledWith(staleId)
      expect(store.getState().workspace.terminals[staleId]).toBeUndefined()
      const panes = selectPanes(store.getState())
      expect(
        panes ? paneShowingItem(panes, terminalItem(staleId)) : undefined,
      ).toBeUndefined()
      expect(toasts.state().toasts).toMatchObject([{ key: "terminal-open:limit" }])
    } finally {
      await act(async () => root.unmount())
    }
  })
})
