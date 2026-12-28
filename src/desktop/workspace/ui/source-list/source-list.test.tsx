// @vitest-environment jsdom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { Provider } from "react-redux"
import { afterEach, beforeEach, expect, it, vi } from "vitest"
import { ClockProvider } from "../../../../clock"
import { isMac } from "../../../adapters/platform"
import { useEdgePeek, type EdgePeekControls } from "../../../adapters/use-edge-peek"
import { panesOf } from "../../../split-panes/model/pane-layout"
import {
  loadWorkspace,
  pinOutput,
  terminalsListed,
  toggleChannel,
} from "../../adapters/store/commands"
import { selectPanes } from "../../adapters/store/selectors"
import { paneShowingItem } from "../../application/workspace-state"
import { terminalItem } from "../../model/pane-item"
import type { TerminalEntry } from "../../model/terminal"
import { fakeSource, testIndex, testStore } from "../../testing"
import { SidebarPeekProvider } from "../workspace-frame"
import { OverviewQuietProvider } from "./overview-quiet"
import { SourceList } from "./source-list"

let host: HTMLDivElement
let react: Root
let peek: EdgePeekControls

beforeEach(() => {
  ;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true
  host = document.createElement("div")
  document.body.append(host)
  react = createRoot(host)
})

afterEach(() => {
  act(() => react.unmount())
  host.remove()
  window.localStorage.removeItem("nessa.desktop.beside")
  vi.useRealTimers()
})

function Folded() {
  peek = useEdgePeek(true, false)
  return (
    <SidebarPeekProvider value={peek}>
      <SourceList variant="channels" open={false} />
    </SidebarPeekProvider>
  )
}

const free = { buttons: 0 }
const wait = (ms: number) => act(() => void vi.advanceTimersByTime(ms))

it("reveals again after Escape dismissed a reveal that held focus", async () => {
  const store = testStore()
  await store.dispatch(loadWorkspace())
  vi.useFakeTimers()
  act(() =>
    react.render(
      <ClockProvider now={() => 0} elapsed={() => 0}>
        <Provider store={store}>
          <OverviewQuietProvider store={store} root={{ current: host }}>
            <Folded />
          </OverviewQuietProvider>
        </Provider>
      </ClockProvider>,
    ),
  )
  act(() => peek.enter(free))
  await wait(200)
  expect(peek.shown).toBe(true)
  const aside = host.querySelector<HTMLElement>("#workspace-sidebar")
  const row = aside?.querySelector<HTMLElement>("button")
  if (!aside || !row) throw new Error("no sidebar row")
  act(() => {
    row.focus()
    peek.holders.onFocus({ target: row })
  })
  act(() => peek.leave(free))
  await wait(400)
  expect(peek.shown).toBe(true)
  act(() => {
    document.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true }))
  })
  expect(peek.shown).toBe(false)
  expect(aside.contains(document.activeElement)).toBe(false)
  act(() => peek.enter(free))
  await wait(200)
  expect(peek.shown).toBe(true)
})

it("opens a focused TerminalBranchRow beside on modifier-Enter in the sidebar tree", async () => {
  window.localStorage.setItem("nessa.desktop.beside", "on")
  const store = testStore(fakeSource(testIndex()), () => ({
    width: 1400,
    height: 900,
    spare: 240,
  }))
  await store.dispatch(loadWorkspace())
  const entry: TerminalEntry = {
    id: "t_00000000000000000000000000000011",
    title: "tree-shell",
    kind: "shell",
    channelId: "desktop",
    requestId: "req-tree",
    folder: "/tmp/project",
    shell: "/bin/zsh",
    runsOn: "here",
    startedAtMs: 2_000,
    state: "running",
  }
  store.dispatch(terminalsListed({ terminals: { [entry.id]: entry } }))
  store.dispatch(toggleChannel({ channelId: "desktop", open: true }))
  act(() =>
    react.render(
      <ClockProvider now={() => 0} elapsed={() => 0}>
        <Provider store={store}>
          <OverviewQuietProvider store={store} root={{ current: host }}>
            <SourceList variant="tree" open />
          </OverviewQuietProvider>
        </Provider>
      </ClockProvider>,
    ),
  )
  const branch = host.querySelector<HTMLElement>(
    `.workspace-terminal-branch-row[data-terminal-row="${entry.id}"]`,
  )
  if (!branch) throw new Error("expected terminal branch row")
  act(() => {
    branch.focus()
    branch.dispatchEvent(
      new KeyboardEvent("keydown", {
        key: "Enter",
        bubbles: true,
        cancelable: true,
        ...(isMac ? { metaKey: true } : { ctrlKey: true }),
      }),
    )
  })
  const panes = selectPanes(store.getState())
  if (!panes) throw new Error("expected panes after modifier-Enter")
  expect(panesOf(panes)).toHaveLength(2)
  expect(paneShowingItem(panes, terminalItem(entry.id))).toBeDefined()
})

it.each(["channels", "tree"] as const)(
  "keeps every row of the %s sidebar inside a list",
  async (variant) => {
    const store = testStore()
    await store.dispatch(loadWorkspace())
    const [session] = Object.keys(store.getState().workspace.sessions)
    store.dispatch(
      pinOutput({
        sessionId: session,
        file: {
          kind: "file",
          artifactId: "a1",
          version: 1,
          name: "report.html",
          digest: "1",
          mediaType: "text/html",
          size: 1,
        },
      }),
    )
    act(() =>
      react.render(
        <ClockProvider now={() => 0} elapsed={() => 0}>
          <Provider store={store}>
            <OverviewQuietProvider store={store} root={{ current: host }}>
              <SourceList variant={variant} open />
            </OverviewQuietProvider>
          </Provider>
        </ClockProvider>,
      ),
    )
    const rows = [...host.querySelectorAll("li")]
    expect(host.querySelector("li .agents-overview-entry")).not.toBeNull()
    expect(host.querySelector('[aria-label="Pinned files"] li')).not.toBeNull()
    expect(rows.filter((row) => !row.parentElement?.matches("ul, ol"))).toEqual([])
  },
)
