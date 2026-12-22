// @vitest-environment jsdom
/**
 * The two layouts differ only in their sidebar region: each is the one shell
 * with a `SidebarRegion`, so the keyboard — every key of the shared map —
 * the switcher and the titlebar's controls are the same in both.
 */
import { readFileSync } from "node:fs"
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { Provider } from "react-redux"
import { afterEach, beforeEach, describe, expect, it, onTestFinished, vi } from "vitest"
import { FoldMark } from "./column-paint"
import { isMac } from "../../../adapters/platform"
import { chordEvent } from "../../../model/keyboard"
import { ClockProvider } from "../../../../clock"
import { makeDesktopStore } from "../../../store"
import { createQuestionFlights } from "../../application/question-flights"
import type { ChannelSource } from "../../application/ports"
import type { ShownWindow } from "../../model/shown-window"
import {
  closePane,
  focusPane,
  loadWorkspace,
  movePane,
  newSession,
  openBeside,
  openSession,
  openWidget,
  closePanelTab,
  selectChannel,
  showPanelTab,
  setComposerText,
  showContent,
  toggleSessionList,
  toggleSidebar,
} from "../../adapters/store/commands"
import { layoutShape, panesOf } from "../../../split-panes/model/pane-layout"
import {
  controlledAnimationFrames,
  fakeSource,
  flushAnimationFrames,
  keptFilter,
  opus,
  roomyGrid,
  settle,
  shownBy,
  testStore,
} from "../../testing"
import { paneItemOf } from "../../model/pane-item"
import { workspaceActions } from "../../adapters/store/slice"
import {
  selectInFront,
  selectSession,
  selectSessionListChosen,
  selectSidebarOpen,
} from "../../adapters/store/selectors"
import {
  openReviewEvent,
  waitingReviewNotices,
} from "../../adapters/gateway/review-notices"
import { DropdownMenu, DropdownMenuContent, DropdownMenuTrigger } from "../../../ui/menu"
import { PaneMenuItems } from "../panes/pane-menu"
import { SessionsInSidebar } from "./sessions-in-sidebar"
import { workspaceShortcuts } from "./shortcuts"
import { ThreeColumns } from "./three-columns"
import { WorkspaceShell, type SidebarRegion } from "./workspace-shell"
import { SidebarFrame } from "../source-list/sidebar-frame"
import { PlaceAttentionProvider, type PlaceAttention } from "../chrome/sidebar-view"
import { openPlaceEvent } from "../../adapters/open-place"
import { sidebarLimits } from "../../model/window-fit"

let host: HTMLDivElement

beforeEach(() => {
  ;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true
  // Advanced, so the composer shows its model chip (`app-mode`); Simple's + is `composer.test.tsx`'s.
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
  // The right panel remembers its place between launches; each test starts closed.
  window.localStorage.removeItem("nessa.desktop.right-panel")
})

afterEach(() => {
  host.remove()
})

type Store = ReturnType<typeof testStore>

/** Focuses the pane at `index` in reading order. */
const focusAt = (store: Store, index: number) => {
  const panes = store.getState().workspace.panes
  const pane = panes ? panesOf(panes)[index] : undefined
  if (pane) store.dispatch(focusPane({ pane: pane.key }))
}

/**
 * The panes a key is pressed over: a and b side by side, b focused — unless
 * the key needs another arrangement to show what it does.
 */
const arrangements: Partial<Record<string, (store: Store) => void>> = {
  focusPane2: (store) => focusAt(store, 0),
  focusNext: (store) => focusAt(store, 0),
  moveRight: (store) => focusAt(store, 0),
  // b beneath a, then c beside: four ways to go.
  focusPane3: (store) => {
    store.dispatch(openBeside({ sessionId: "c", side: "right" }))
    focusAt(store, 0)
  },
  focusPane4: (store) => {
    store.dispatch(openBeside({ sessionId: "c", side: "bottom" }))
    store.dispatch(openBeside({ sessionId: "d", side: "right" }))
    focusAt(store, 0)
  },
  moveUp: (store) => store.dispatch(openBeside({ sessionId: "c", side: "bottom" })),
  moveDown: (store) => {
    store.dispatch(openBeside({ sessionId: "c", side: "bottom" }))
    focusAt(store, 1)
  },
}

/** A layout over a store with a and b open side by side, arranged for `command`. */
async function render(Layout: typeof ThreeColumns, command = "", store = testStore()) {
  await store.dispatch(loadWorkspace())
  await settle()
  store.dispatch(openBeside({ sessionId: "b" }))
  arrangements[command]?.(store)
  await settle()
  const root = createRoot(host)
  await act(async () =>
    root.render(
      <Provider store={store}>
        <ClockProvider now={() => 1000} elapsed={() => 1000}>
          <Layout hostKind="browser" browserSurface />
        </ClockProvider>
      </Provider>,
    ),
  )
  return { store, root }
}

/** What a key did: to the panes, the columns, the content region, and any dialog it opened. */
function outcome(store: ReturnType<typeof testStore>) {
  const state = store.getState().workspace
  return {
    panes: state.panes ? layoutShape(state.panes) : "",
    focused: state.panes?.focused,
    shown: state.panes?.columns.flatMap((column) =>
      column.panes.map((pane) => {
        const shown = shownBy(pane)
        return shown.startsWith("id-") ? "new" : shown
      }),
    ),
    sidebar: state.chrome.sidebar,
    content: state.content,
    card: state.chatDetails.card?.pane ?? null,
    dialog:
      host
        .querySelector('[role="dialog"]:not([data-chat-details-card])')
        ?.getAttribute("aria-label") ?? null,
    panel: host.querySelector<HTMLElement>("[data-workspace]")?.dataset.panel,
  }
}

const press = (command: string) => {
  const binding = workspaceShortcuts.find((each) => each.command === command)
  if (!binding) throw new Error(`no ${command}`)
  window.dispatchEvent(
    new KeyboardEvent("keydown", { ...chordEvent(binding.chord, isMac), bubbles: true }),
  )
}

describe("both layouts are the one shell", () => {
  for (const [name, Layout] of [
    ["three columns", ThreeColumns],
    ["sessions in the sidebar", SessionsInSidebar],
  ] as const)
    it(`opens the switcher with ⌘K and ⌘\\, and carries the same titlebar, in ${name}`, async () => {
      const store = testStore()
      await store.dispatch(loadWorkspace())
      await settle()
      const root = createRoot(host)
      await act(async () =>
        root.render(
          <Provider store={store}>
            <ClockProvider now={() => 1000} elapsed={() => 1000}>
              <Layout hostKind="browser" browserSurface />
            </ClockProvider>
          </Provider>,
        ),
      )
      const titlebar = [
        ...host.querySelectorAll(".workspace-titlebar-navigation button"),
      ].map((button) => button.getAttribute("aria-label")?.replace(/ \(.*\)$/, ""))
      expect(titlebar).toEqual(
        name === "three columns"
          ? ["Hide Sidebar", "Hide Session List"]
          : ["Hide Sidebar", "New Session"],
      )
      await act(async () => press("switcher"))
      expect(host.querySelector('[role="dialog"]')?.getAttribute("aria-label")).toBe(
        "Jump to",
      )
      await act(async () => press("switcher"))
      expect(host.querySelector('[role="dialog"]')).toBeNull()
      await act(async () => press("openBeside"))
      expect(host.querySelector('[role="dialog"]')?.getAttribute("aria-label")).toBe(
        "Open beside",
      )
      await act(async () => root.unmount())
    })
})

describe("the right panel, in both layouts", () => {
  // Wide enough that the panel's room folds no column.
  const width = window.innerWidth
  beforeEach(() => {
    window.innerWidth = 2400
  })
  afterEach(() => {
    window.innerWidth = width
  })
  for (const [name, Layout] of [
    ["three columns", ThreeColumns],
    ["sessions in the sidebar", SessionsInSidebar],
  ] as const)
    it(`opens, expands for the chat in front, docks for what brings another and for Escape, and remembers its place, in ${name}`, async () => {
      const { store, root } = await render(Layout)
      const panel = () => host.querySelector<HTMLElement>("#workspace-panel") ?? host
      const button = (label: string) =>
        [
          ...host.querySelectorAll<HTMLButtonElement>(
            ".workspace-titlebar-trailing button",
          ),
        ].find((each) => each.getAttribute("aria-label")?.startsWith(label))
      expect(panel().hasAttribute("inert")).toBe(true)
      expect(button("Expand Panel")).toBeUndefined()
      await act(async () => button("Show Panel")?.click())
      expect(panel().hasAttribute("inert")).toBe(false)
      expect(panel().textContent).toBe("Nothing open")
      expect(host.querySelector('[aria-label="Resize Panel"]')).not.toBeNull()
      // Maximized, it covers the workspace: what is under it is inert.
      await act(async () => button("Expand Panel")?.click())
      expect(panel().dataset.maximized).toBe("true")
      const sidebar = host.querySelector<HTMLElement>(".workspace-sidebar") ?? host
      const covered = () =>
        [".workspace-sidebar", ".split-panes-grid", ".workspace-overview-layer"].map(
          (selector) => host.querySelector(selector)?.closest("[inert]") !== null,
        )
      expect(covered()).toEqual([true, true, true])
      expect(panel().closest("[inert]")).toBeNull()
      // It is the chat in front's, and no toggle for the columns it covers shows.
      expect(button("Restore Panel")?.getAttribute("aria-pressed")).toBe("true")
      expect(
        host.querySelector('.workspace-titlebar [aria-controls="workspace-sidebar"]'),
      ).toBeNull()
      expect(
        [...host.querySelectorAll(".workspace-titlebar button")].some((each) =>
          each.getAttribute("aria-label")?.includes("Session List"),
        ),
      ).toBe(false)
      // A window key brings the workspace back before it acts, so what it opens is seen.
      await act(async () => press("switcher"))
      expect(panel().dataset.maximized).toBeUndefined()
      expect(covered()).toEqual([false, false, false])
      expect(host.querySelector('[role="dialog"]')).not.toBeNull()
      await act(async () => press("switcher"))
      await act(async () => button("Expand Panel")?.click())
      // A session brought in front by anything else — a notice, a menu — docks it too.
      await act(async () => store.dispatch(openSession({ sessionId: "a" })))
      expect(panel().dataset.maximized).toBeUndefined()
      expect(covered()).toEqual([false, false, false])
      // And the overview over the panes.
      await act(async () => button("Expand Panel")?.click())
      await act(async () => store.dispatch(showContent({ content: "agents" })))
      expect(panel().dataset.maximized).toBeUndefined()
      await act(async () => store.dispatch(showContent({ content: "panes" })))
      await act(async () => button("Expand Panel")?.click())
      expect(panel().dataset.maximized).toBe("true")
      // An Escape a menu or dialog over it takes is theirs, not the panel's.
      const menu = document.createElement("div")
      menu.setAttribute("role", "menu")
      document.body.append(menu)
      await act(async () =>
        menu.dispatchEvent(
          new KeyboardEvent("keydown", { key: "Escape", bubbles: true }),
        ),
      )
      menu.remove()
      expect(panel().dataset.maximized).toBe("true")
      await act(async () =>
        window.dispatchEvent(
          new KeyboardEvent("keydown", { key: "Escape", bubbles: true }),
        ),
      )
      expect(panel().dataset.maximized).toBeUndefined()
      expect(covered()).toEqual([false, false, false])
      expect(sidebar.closest("[inert]")).toBeNull()
      expect(
        JSON.parse(window.localStorage.getItem("nessa.desktop.right-panel") ?? "null"),
      ).toMatchObject({
        open: true,
      })
      // ⌥⌘B while expanded hides it: docked, closed, and remembered closed.
      await act(async () => button("Expand Panel")?.click())
      await act(async () => press("togglePanel"))
      expect(panel().hasAttribute("inert")).toBe(true)
      expect(panel().dataset.maximized).toBeUndefined()
      expect(covered()).toEqual([false, false, false])
      expect(
        JSON.parse(window.localStorage.getItem("nessa.desktop.right-panel") ?? "null"),
      ).toMatchObject({ open: false })
      await act(async () => root.unmount())
    })

  it("is room the side columns are fitted around: opened in a narrow window, a column folds for it", async () => {
    // Open beside two panes at this width, nothing folds; the panel's room does.
    const folds: Record<string, boolean>[] = []
    for (const panel of [false, true]) {
      window.innerWidth = 1500
      window.localStorage.setItem(
        "nessa.desktop.right-panel",
        JSON.stringify({ open: panel, width: 360 }),
      )
      const { store, root } = await render(ThreeColumns)
      await act(async () => settle())
      const chrome = store.getState().workspace.chrome
      folds.push({ sidebar: chrome.sidebar.folded, list: chrome.sessionList.folded })
      await act(async () => root.unmount())
    }
    expect(folds[0]).toEqual({ sidebar: false, list: false })
    expect(folds[1]).not.toEqual(folds[0])
  })

  it("moves its edge, and the sidebar's, from the widths they are drawn at", async () => {
    window.localStorage.setItem(
      "nessa.desktop.right-panel",
      JSON.stringify({ open: true, width: 360 }),
    )
    const { store, root } = await render(ThreeColumns)
    const key = (label: string, code: string) =>
      act(async () =>
        host
          .querySelector(`[aria-label="${label}"]`)
          ?.dispatchEvent(new KeyboardEvent("keydown", { key: code, bubbles: true })),
      )
    const stored = () =>
      JSON.parse(window.localStorage.getItem("nessa.desktop.right-panel") ?? "null")
    // One arrow is one step either way: the box's gutter is not counted in.
    await key("Resize Panel", "ArrowLeft")
    expect(stored()).toEqual({ open: true, width: 376 })
    await key("Resize Panel", "ArrowRight")
    expect(stored()).toEqual({ open: true, width: 360 })
    await key("Resize Sidebar", "ArrowRight")
    expect(store.getState().workspace.chrome.sidebarWidth).toBe(256)
    await key("Resize Sidebar", "ArrowLeft")
    expect(store.getState().workspace.chrome.sidebarWidth).toBe(240)
    await act(async () => root.unmount())
  })
})

describe("the window tells its agents the focused chat's panel", () => {
  const subagents = { plugin: "subagents", id: "chat" }
  const app = { plugin: "mcp:huddle", id: "call-1" }
  const notes = { plugin: "subagents", id: "other" }

  it("publishes closed, open with tabs, the front tab, a chat switch, and the last tab closing", async () => {
    const told: (ShownWindow | null)[] = []
    let next = 0
    const store = makeDesktopStore({
      workspace: fakeSource(),
      now: () => 1000,
      newId: () => `id-${++next}`,
      measure: () => roomyGrid,
      overviewFilter: keptFilter(),
      questionFlights: createQuestionFlights(),
      windowPublisher: {
        windowId: "7d9f2a4e-1b3c-4d5e-8f60-718293a4b5c6",
        publish: (window) => told.push(window),
        settled: async () => told.length,
      },
    })
    await store.dispatch(loadWorkspace())
    await settle()
    const root = createRoot(host)
    await act(async () =>
      root.render(
        <Provider store={store}>
          <ClockProvider now={() => 1000} elapsed={() => 1000}>
            <ThreeColumns hostKind="browser" browserSurface />
          </ClockProvider>
        </Provider>,
      ),
    )
    const panelOf = () => told.at(-1)?.panel
    const drawn = () => host.querySelector<HTMLElement>("[data-workspace]")?.dataset.panel
    expect(panelOf()).toEqual({ open: false, tabs: [], front: null })
    expect(drawn()).toBe("closed")

    await act(async () => {
      store.dispatch(openWidget({ widget: subagents, place: "panel", origin: "a" }))
      store.dispatch(openWidget({ widget: app, place: "panel", origin: "a" }))
    })
    expect(drawn()).toBe("open")
    expect(panelOf()).toEqual({ open: true, tabs: [subagents, app], front: app })

    await act(async () => {
      store.dispatch(showPanelTab({ sessionId: "a", widget: subagents }))
    })
    expect(panelOf()?.front).toEqual(subagents)
    expect(panelOf()?.tabs).toEqual([subagents, app])

    const hide = [...host.querySelectorAll("button")].find((button) =>
      button.getAttribute("aria-label")?.startsWith("Hide Panel"),
    )
    await act(async () => hide?.click())
    expect(drawn()).toBe("closed")
    expect(panelOf()).toEqual({ open: false, tabs: [subagents, app], front: subagents })

    const show = [...host.querySelectorAll("button")].find((button) =>
      button.getAttribute("aria-label")?.startsWith("Show Panel"),
    )
    await act(async () => show?.click())
    expect(panelOf()?.open).toBe(true)

    await act(async () => {
      store.dispatch(openBeside({ sessionId: "b" }))
      store.dispatch(openWidget({ widget: notes, place: "panel", origin: "b" }))
    })
    expect(panelOf()).toEqual({ open: true, tabs: [notes], front: notes })

    const back = store.getState().workspace.panes
    const pane = back && panesOf(back).find((each) => shownBy(each) === "a")
    await act(async () => {
      if (pane) store.dispatch(focusPane({ pane: pane.key }))
    })
    expect(panelOf()?.tabs).toEqual([subagents, app])

    await act(async () => {
      store.dispatch(closePanelTab({ sessionId: "a", widget: subagents }))
      store.dispatch(closePanelTab({ sessionId: "a", widget: app }))
    })
    expect(panelOf()).toEqual({ open: true, tabs: [], front: null })
    expect(host.querySelector("#workspace-panel")?.textContent).toBe("Nothing open")
    await act(async () => root.unmount())
  })
})

describe("Agents in the sidebar is a place to go, like a channel", () => {
  for (const [name, Layout] of [
    ["three columns", ThreeColumns],
    ["sessions in the sidebar", SessionsInSidebar],
  ] as const)
    it(`opens the overview, keeps it open when chosen again, and leaves it for a channel, in ${name}`, async () => {
      const store = testStore()
      await store.dispatch(loadWorkspace())
      await settle()
      const root = createRoot(host)
      await act(async () =>
        root.render(
          <Provider store={store}>
            <ClockProvider now={() => 1000} elapsed={() => 1000}>
              <Layout hostKind="browser" browserSurface />
            </ClockProvider>
          </Provider>,
        ),
      )
      const agents = () => host.querySelector<HTMLButtonElement>(".agents-overview-entry")
      const current = () =>
        [...host.querySelectorAll('.workspace-sidebar [aria-current="page"]')].map(
          (row) => row.textContent?.trim(),
        )
      const channel = () =>
        [...host.querySelectorAll<HTMLButtonElement>(".workspace-sidebar button")].find(
          (row) => row.textContent?.trim().startsWith("desktop"),
        )
      const shown = () =>
        host.querySelector("[data-workspace]")?.getAttribute("data-content")

      await act(async () => agents()?.click())
      expect(shown()).toBe("agents")
      await act(async () => agents()?.click())
      expect(shown()).toBe("agents")
      // The rows' current page waits out the overview's own frames
      // (`overview-quiet.ts`).
      for (
        let frame = 0;
        frame < 48 && current().some((row) => !row?.startsWith("Agents"));
        frame++
      )
        await act(
          async () =>
            new Promise<void>((resolve) => requestAnimationFrame(() => resolve())),
        )
      expect(current()).toEqual([expect.stringMatching(/^Agents/)])

      await act(async () => channel()?.click())
      expect(shown()).toBe("panes")
      expect(current()).not.toContainEqual(expect.stringMatching(/^Agents/))
      await act(async () => root.unmount())
    })
})

describe("every key of the shared map does the same in both layouts", () => {
  // A window wide enough that neither layout folds a column for room: what a
  // key does is then the key's, not the width's.
  const width = window.innerWidth
  beforeEach(() => {
    window.innerWidth = 2400
  })
  afterEach(() => {
    window.innerWidth = width
  })
  // Where a layout has no session list, ⌥⌘S has none to show and ⌘F jumps
  // instead of searching it: the one difference the ADR names.
  const byRegion: Partial<Record<string, { columns: unknown; sidebar: unknown }>> = {
    toggleSessionList: { columns: "list", sidebar: "nothing" },
    search: { columns: null, sidebar: "Jump to" },
  }
  const pressAll = async (command: string, Layout: typeof ThreeColumns) => {
    window.localStorage.removeItem("nessa.desktop.right-panel")
    const { store, root } = await render(Layout, command)
    const list = () => store.getState().workspace.chrome.sessionList.open
    const listBefore = list()
    const before = outcome(store)
    await act(async () => press(command))
    await act(async () => settle())
    const after = outcome(store)
    const result = { before, after, list: list() !== listBefore ? "list" : "nothing" }
    await act(async () => root.unmount())
    return result
  }
  for (const binding of workspaceShortcuts)
    it(`answers ${binding.command} alike`, async () => {
      const columns = await pressAll(binding.command, ThreeColumns)
      const sidebar = await pressAll(binding.command, SessionsInSidebar)
      const region = byRegion[binding.command]
      if (region) {
        if (binding.command === "toggleSessionList") {
          expect(columns.list).toBe(region.columns)
          expect(sidebar.list).toBe(region.sidebar)
        } else {
          expect(columns.after.dialog).toBe(region.columns)
          expect(sidebar.after.dialog).toBe(region.sidebar)
        }
        return
      }
      expect(sidebar.after).toEqual(columns.after)
      // ⌘J asks the gateway for a terminal; this window has no gateway, so it
      // does nothing in either layout (`newTerminal`, terminal-commands.test.ts).
      if (binding.command === "newTerminal") return
      // And it did something: every key in the map is one the window answers.
      expect(columns.after, binding.command).not.toEqual(columns.before)
    })
})

describe("the Agents entry is not marked on the open's own paint", () => {
  it("waits two frames, then takes the current page", async () => {
    const frames = controlledAnimationFrames()
    let root: Root | undefined
    try {
      ;({ root } = await render(SessionsInSidebar))
      // Mount's own frames, one `act` each, so an update that queues the next
      // frame is visible to the following step (`flushAnimationFrames`).
      // Whatever is still queued is not the entry's contract.
      await flushAnimationFrames(frames, act)
      const entry = () => host.querySelector<HTMLButtonElement>(".agents-overview-entry")
      const stacks = () => frames.pendingStacks().join("\n")
      await act(async () => entry()?.click())
      expect(entry()?.getAttribute("data-active"), stacks()).not.toBe("true")
      expect(entry()?.getAttribute("aria-current") ?? null).toBeNull()
      await act(async () => frames.runFrame())
      expect(entry()?.getAttribute("data-active"), stacks()).not.toBe("true")
      await act(async () => frames.runFrame())
      // The kit's row writes data-active either way; "true" is the mark.
      expect(entry()?.getAttribute("data-active"), stacks()).toBe("true")
      expect(entry()?.getAttribute("aria-current")).toBe("page")
    } finally {
      try {
        if (root) await act(async () => root?.unmount())
      } finally {
        frames.restore()
      }
    }
  })
})

describe("⇧⌘A and the sidebar's Agents entry always open the overview, with nothing to turn on", () => {
  for (const [name, Layout] of [
    ["three columns", ThreeColumns],
    ["sessions in the sidebar", SessionsInSidebar],
  ] as const)
    it(`in ${name}`, async () => {
      // A fresh window: nothing stored, nothing chosen in Settings.
      const { store, root } = await render(Layout)
      const entry = host.querySelector(".workspace-sidebar .agents-overview-entry")
      expect(entry?.textContent).toContain("Agents")
      // The overview holds what waits and what runs: no separate rows for them.
      const rows = [...host.querySelectorAll(".workspace-sidebar button")].map((row) =>
        row.textContent?.trim(),
      )
      expect(rows).not.toContainEqual(expect.stringMatching(/^(Needs you|Running)/))
      expect(store.getState().workspace.content).toBe("panes")
      await act(async () => press("showOverview"))
      expect(store.getState().workspace.content).toBe("agents")
      // A place, as the entry is: asked again, it stays.
      await act(async () => press("showOverview"))
      expect(store.getState().workspace.content).toBe("agents")
      await act(async () => root.unmount())
    })
})

describe("a layout can draw its own sidebar and take ⇧⌘A to its own place", () => {
  const asked: string[] = []
  const OwnSidebar = ({ open }: { open: boolean }) => (
    <SidebarFrame variant="own" open={open}>
      <nav className="own-sidebar">Own</nav>
    </SidebarFrame>
  )
  const region: SidebarRegion = {
    sidebar: {
      variant: "channels",
      defaultWidth: 240,
      limits: sidebarLimits,
      view: OwnSidebar,
    },
    sessionList: false,
    arrangement: "columns",
    showAgents: () => {
      asked.push("agents")
      return { type: "test/ownAgents" }
    },
  }
  const OwnLayout = (props: Parameters<typeof ThreeColumns>[0]) => (
    <WorkspaceShell region={region} {...props} />
  )

  it("draws its sidebar in the shared frame, with the footer and the resize edge kept", async () => {
    const { root } = await render(OwnLayout)
    const sidebar = host.querySelector<HTMLElement>("#workspace-sidebar")
    expect(sidebar?.dataset.variant).toBe("own")
    expect(sidebar?.querySelector(".own-sidebar")?.textContent).toBe("Own")
    expect(sidebar?.querySelector(".agents-overview-entry")).toBeNull()
    expect(sidebar?.querySelector(".workspace-identity")).not.toBeNull()
    expect(host.querySelector('[aria-label="Resize Sidebar"]')).not.toBeNull()
    await act(async () => root.unmount())
  })

  it("sends ⇧⌘A to the layout's place and leaves the overview closed", async () => {
    const { store, root } = await render(OwnLayout)
    asked.length = 0
    await act(async () => press("showOverview"))
    expect(asked).toEqual(["agents"])
    expect(store.getState().workspace.content).toBe("panes")
    await act(async () => root.unmount())
  })
  it("turns the sidebar back to Tasks for ⇧⌘A even when the store sees no change", async () => {
    const width = window.innerWidth
    window.innerWidth = 2400
    onTestFinished(() => {
      window.innerWidth = width
    })
    const { store, root } = await render(OwnLayout)
    const mark = () => host.querySelector<HTMLButtonElement>(".sidebar-view-toggle")
    await act(async () => mark()?.click())
    expect(mark()?.dataset.view).toBe("places")
    expect(host.querySelector('[data-cover="place-view"]')).not.toBeNull()
    await act(async () => press("showOverview"))
    expect(store.getState().workspace.content).toBe("panes")
    expect(mark()?.dataset.view).toBe("tasks")
    expect(host.querySelector('[data-cover="place-view"]')).toBeNull()
    await act(async () => root.unmount())
  })
})

describe("the sidebar's Places view", () => {
  // Room for every column: the mark is in the sidebar, which a narrow window folds.
  const width = window.innerWidth
  beforeEach(() => {
    window.innerWidth = 2400
  })
  afterEach(() => {
    window.innerWidth = width
  })
  for (const [name, Layout] of [
    ["three columns", ThreeColumns],
    ["sessions in the sidebar", SessionsInSidebar],
  ] as const)
    it(`flips from the mark, hides Tasks, and puts everything beside it out of reach, in ${name}`, async () => {
      const { store, root } = await render(Layout)
      const mark = () => host.querySelector<HTMLButtonElement>(".sidebar-view-toggle")
      const tasks = () => host.querySelector<HTMLElement>(".workspace-sidebar-tasks")
      const content = () => host.querySelector<HTMLElement>(".workspace-content")
      const overview = () => host.querySelector<HTMLElement>(".workspace-overview-layer")
      // The overview open first: the place's page stands over it too.
      await act(async () => press("showOverview"))
      // What the overview reads as it opens lands first, as before a person's click.
      await act(async () => settle())
      expect(overview()).not.toBeNull()
      await act(async () => mark()?.click())
      expect(mark()?.dataset.view).toBe("places")
      expect(mark()?.getAttribute("aria-pressed")).toBe("true")
      expect(tasks()?.hidden).toBe(true)
      expect(
        [...host.querySelectorAll(".sidebar-place")].map((row) => row.textContent),
      ).toEqual(["Devices", "Issues"])
      expect(content()?.hasAttribute("inert")).toBe(true)
      expect(overview()?.hasAttribute("inert")).toBe(true)
      expect(host.querySelector(".desktop-identity-button")?.textContent).toBe(
        "nessa Studio",
      )
      // Back by the mark: the overview in reach again, still over the panes.
      await act(async () => mark()?.click())
      expect(mark()?.dataset.view).toBe("tasks")
      expect(tasks()?.hidden).toBe(false)
      expect(overview()?.hasAttribute("inert")).toBe(false)
      // Something new in front, from the store alone, turns it back too.
      await act(async () => mark()?.click())
      await act(async () => {
        store.dispatch(showContent({ content: "panes" }))
      })
      expect(mark()?.dataset.view).toBe("tasks")
      // A key that changes only what the chat in front shows turns it back too.
      await act(async () => mark()?.click())
      await act(async () => press("toggleChatDetails"))
      expect(store.getState().workspace.chatDetails.card).not.toBeNull()
      expect(mark()?.dataset.view).toBe("tasks")
      await act(async () => press("toggleChatDetails"))
      // Places is a screen of its own: the window's columns changing leaves
      // it where it is, and it offers no right panel or session list controls.
      const button = (label: string) =>
        [...host.querySelectorAll<HTMLButtonElement>(".workspace-titlebar button")].find(
          (each) => each.getAttribute("aria-label")?.startsWith(label),
        )
      const panel = () => host.querySelector<HTMLElement>("#workspace-panel")
      const workspace = () => host.querySelector<HTMLElement>("[data-workspace]")
      // The panel shown and expanded on Tasks first: it waits under the page.
      await act(async () => button("Show Panel")?.click())
      await act(async () => button("Expand Panel")?.click())
      expect(panel()?.dataset.maximized).toBe("true")
      await act(async () => mark()?.click())
      expect(mark()?.dataset.view).toBe("places")
      expect(workspace()?.dataset.page).toBe("true")
      expect(button("Show Panel") ?? button("Hide Panel")).toBeUndefined()
      expect(button("Expand Panel") ?? button("Collapse Panel")).toBeUndefined()
      expect(button("Show Session List") ?? button("Hide Session List")).toBeUndefined()
      expect(button("New Session")).toBeUndefined()
      // Its sidebar is in reach though the panel is still maximized under it.
      expect(mark()?.closest("[inert]")).toBeNull()
      expect(panel()?.closest("[inert]")).not.toBeNull()
      // The sidebar's button and key act and keep the page.
      await act(async () => button("Hide Sidebar")?.click())
      expect(selectSidebarOpen(store.getState())).toBe(false)
      expect(mark()?.dataset.view).toBe("places")
      await act(async () => press("toggleSidebar"))
      expect(selectSidebarOpen(store.getState())).toBe(true)
      expect(mark()?.dataset.view).toBe("places")
      // The panel's and the list's keys are declined.
      const listOpen = selectSessionListChosen(store.getState())
      await act(async () => press("togglePanel"))
      await act(async () => press("toggleSessionList"))
      expect(mark()?.dataset.view).toBe("places")
      expect(panel()?.dataset.maximized).toBe("true")
      expect(selectSessionListChosen(store.getState())).toBe(listOpen)
      // Escape, and a key that acts on the chats but declines (no fourth
      // pane), leave the page and the maximized panel under it as they were.
      await act(async () => {
        window.dispatchEvent(
          new KeyboardEvent("keydown", { key: "Escape", bubbles: true }),
        )
      })
      await act(async () => press("focusPane4"))
      expect(mark()?.dataset.view).toBe("places")
      expect(panel()?.dataset.maximized).toBe("true")
      // A column changed from elsewhere (an agent, the window's width) keeps it too.
      await act(async () => store.dispatch(toggleSessionList()))
      expect(mark()?.dataset.view).toBe("places")
      // Back by the mark: the panel as it was, still maximized and in reach.
      await act(async () => {
        mark()?.focus()
        mark()?.click()
      })
      expect(mark()?.dataset.view).toBe("tasks")
      expect(workspace()?.dataset.page).toBeUndefined()
      expect(panel()?.dataset.maximized).toBe("true")
      // The caret comes into it, not left on the mark under the panel.
      expect(panel()?.contains(document.activeElement)).toBe(true)
      // Work brought in front from a page turns back to Tasks and docks the
      // panel, so what it brings is seen, even when nothing new comes in
      // front (here chat details on the chat already there).
      await act(async () => mark()?.click())
      await act(async () => press("toggleChatDetails"))
      expect(mark()?.dataset.view).toBe("tasks")
      expect(panel()?.dataset.maximized).toBeUndefined()
      expect(panel()?.closest("[inert]")).toBeNull()
      // Search is a jump where no session list shows: it only asks, and the
      // page stays until the switcher's pick. With a list it searches the
      // list, which is on Tasks, so it turns back.
      await act(async () => mark()?.click())
      await act(async () => press("search"))
      expect(mark()?.dataset.view).toBe(Layout === SessionsInSidebar ? "places" : "tasks")
      if (Layout === SessionsInSidebar) await act(async () => press("switcher"))
      // A project chosen (from the Tasks sidebar beside Shared with you, say)
      // is work asked for: it turns back.
      if (mark()?.dataset.view === "tasks") await act(async () => mark()?.click())
      const other = store
        .getState()
        .workspace.channels.find(
          (channel) => channel.id !== store.getState().workspace.view.channelId,
        )
      expect(other).toBeDefined()
      await act(async () => store.dispatch(selectChannel({ channelId: other?.id ?? "" })))
      expect(mark()?.dataset.view).toBe("tasks")
      await act(async () => root.unmount())
    })
  for (const [name, Layout] of [
    ["three columns", ThreeColumns],
    ["sessions in the sidebar", SessionsInSidebar],
  ] as const)
    it(`[SIDEBAR-003|test|chat-behind-deleted-elsewhere] keeps the page in ${name} when the chat behind it goes`, async () => {
      const { store, root } = await render(Layout)
      const mark = () => host.querySelector<HTMLButtonElement>(".sidebar-view-toggle")
      await act(async () => store.dispatch(openSession({ sessionId: "a" })))
      await act(async () => mark()?.click())
      expect(mark()?.dataset.view).toBe("places")
      const { sessions } = store.getState().workspace
      await act(async () =>
        store.dispatch(
          workspaceActions.sessionRemoved({
            sessionId: "a",
            revision: (sessions.a?.revision ?? 0) + 1,
            draftId: "after",
          }),
        ),
      )
      const fellBackTo = selectInFront(store.getState())
      expect(fellBackTo).not.toBe("s:a")
      expect(mark()?.dataset.view).toBe("places")
      await act(async () => void store.dispatch(newSession()))
      expect(selectInFront(store.getState())).not.toBe(fellBackTo)
      expect(mark()?.dataset.view).toBe("tasks")
      await act(async () => root.unmount())
    })
  it("fits a page as itself, and leaves Tasks's fit as Tasks left it", async () => {
    // Too narrow for the sidebar beside the list and a pane, wide enough
    // for the sidebar beside one page.
    window.innerWidth = 900
    const { store, root } = await render(ThreeColumns)
    const mark = () => host.querySelector<HTMLButtonElement>(".sidebar-view-toggle")
    const shown = () => selectSidebarOpen(store.getState())
    expect(shown()).toBe(false)
    // The folded sidebar holds the mark, so the place opens as an agent opens it.
    await act(async () => {
      window.dispatchEvent(openPlaceEvent("devices"))
    })
    expect(mark()?.dataset.view).toBe("places")
    expect(shown()).toBe(true)
    // Back on Tasks, the fold the window made for Tasks is made again.
    await act(async () => mark()?.click())
    expect(shown()).toBe(false)
    // A sidebar the person showed in the narrow window stays shown after a
    // trip to the page: the room Tasks has did not change.
    await act(async () => store.dispatch(toggleSidebar({ open: true })))
    expect(shown()).toBe(true)
    await act(async () => mark()?.click())
    await act(async () => mark()?.click())
    expect(mark()?.dataset.view).toBe("tasks")
    expect(shown()).toBe(true)
    await act(async () => root.unmount())
  })
  for (const [name, Layout] of [
    ["three columns", ThreeColumns],
    ["sessions in the sidebar", SessionsInSidebar],
  ] as const)
    it(`opens the New project dialog over the place in ${name}`, async () => {
      let next = 0
      const { store, root } = await render(
        Layout,
        "",
        makeDesktopStore({
          workspace: fakeSource(),
          now: () => 1000,
          newId: () => `id-${++next}`,
          measure: () => roomyGrid,
          overviewFilter: keptFilter(),
          questionFlights: createQuestionFlights(),
          channels: {} as ChannelSource,
        }),
      )
      await act(async () => {
        store.dispatch(
          workspaceActions.channelCreationOpened({
            opening: "opening",
            model: { provider: "anthropic", modelId: "model" },
          }),
        )
      })
      const dialog = () => document.querySelector<HTMLElement>(".new-project")
      await vi.waitFor(() => expect(dialog()).not.toBeNull())
      await act(async () => {
        document.activeElement?.dispatchEvent(
          new KeyboardEvent("keydown", { key: "Escape", bubbles: true }),
        )
      })
      await vi.waitFor(() =>
        expect(store.getState().workspace.channelCreation).toBeNull(),
      )
      await act(async () => root.unmount())
    })
})

describe("a widget over the panes keeps the sidebar's choice, and ⌘W closes it alone", () => {
  const run = { plugin: "experiments", id: "run" }
  for (const [name, Layout] of [
    ["three columns", ThreeColumns],
    ["sessions in the sidebar", SessionsInSidebar],
  ] as const)
    it(`in ${name}`, async () => {
      const { store, root } = await render(Layout)
      const current = () =>
        [...host.querySelectorAll('.workspace-sidebar [aria-current="page"]')].map(
          (row) => row.textContent?.trim(),
        )
      const overPanes = current()
      expect(overPanes).not.toEqual([])
      await act(async () => store.dispatch(openWidget({ widget: run, place: "window" })))
      // The channel and the focused session stay chosen beside it.
      expect(current()).toEqual(overPanes)
      await act(async () => store.dispatch(showContent({ content: "agents" })))
      // The rows' current page waits out the overview's own frames
      // (`overview-quiet.ts`).
      for (
        let frame = 0;
        frame < 48 && current().some((row) => !row?.startsWith("Agents"));
        frame++
      )
        await act(
          async () =>
            new Promise<void>((resolve) => requestAnimationFrame(() => resolve())),
        )
      expect(current()).toEqual([expect.stringMatching(/^Agents/)])

      await act(async () => store.dispatch(openWidget({ widget: run, place: "window" })))
      const panes = store.getState().workspace.panes
      await act(async () => press("closePane"))
      expect(store.getState().workspace.content).toBe("panes")
      expect(store.getState().workspace.panes).toBe(panes)

      await act(async () => store.dispatch(openWidget({ widget: run, place: "window" })))
      await act(async () => press("showOverview"))
      expect(store.getState().workspace.content).toBe("agents")
      await act(async () => root.unmount())
    })
})

describe("what waits in a place", () => {
  const width = window.innerWidth
  beforeEach(() => {
    window.innerWidth = 2400
  })
  afterEach(() => {
    window.innerWidth = width
  })
  it("[NINTRO-010|test|devices-row-badge] a phone waiting puts a count on the Devices row and a dot on the mark while Tasks shows", async () => {
    const { store, root } = await render(ThreeColumns)
    const draw = (attention: PlaceAttention) =>
      act(async () =>
        root.render(
          <Provider store={store}>
            <ClockProvider now={() => 1000} elapsed={() => 1000}>
              <PlaceAttentionProvider attention={attention}>
                <ThreeColumns hostKind="browser" browserSurface />
              </PlaceAttentionProvider>
            </ClockProvider>
          </Provider>,
        ),
      )
    const mark = () => host.querySelector<HTMLButtonElement>(".sidebar-view-toggle")
    const row = () => host.querySelector<HTMLElement>(".sidebar-place")
    const badge = () => row()?.closest("li")?.querySelector(".workspace-badge")
    await draw({ devices: 1 })
    expect(mark()?.dataset.view).toBe("tasks")
    expect(mark()?.hasAttribute("data-attention")).toBe(true)
    expect(mark()?.getAttribute("aria-label")).toBe("Show Places (Devices needs you)")
    await act(async () => mark()?.click())
    expect(mark()?.hasAttribute("data-attention")).toBe(false)
    expect(row()?.getAttribute("aria-label")).toBe("Devices 1 phone wants to connect")
    expect(badge()?.textContent).toBe("1")
    expect(badge()?.getAttribute("data-tone")).toBe("needs")
    await draw({ devices: 2 })
    expect(row()?.getAttribute("aria-label")).toBe("Devices 2 phones want to connect")
    await draw({})
    expect(badge()).toBeFalsy()
    expect(row()?.getAttribute("aria-label")).toBe("Devices")
    await act(async () => mark()?.click())
    expect(mark()?.hasAttribute("data-attention")).toBe(false)
    expect(mark()?.getAttribute("aria-label")).toBe("Show Places")
    await act(async () => root.unmount())
  })
})

describe("a session's row carries its session to the panes by its pane item", () => {
  for (const [name, Layout] of [
    ["three columns", ThreeColumns],
    ["sessions in the sidebar", SessionsInSidebar],
  ] as const)
    it(`in ${name}`, async () => {
      const { root } = await render(Layout)
      const carried = [
        ...host.querySelectorAll("[data-session-row][data-drag-item]"),
      ].map((row) => ({
        row: row.getAttribute("data-session-row"),
        item: paneItemOf(row.getAttribute("data-drag-item") ?? ""),
      }))
      expect(carried.length).toBeGreaterThan(0)
      for (const { row, item } of carried)
        expect(item).toEqual({ kind: "session", sessionId: row })
      await act(async () => root.unmount())
    })
})

describe("a pane's close is offered where closing it does something", () => {
  it("offers it on every pane of several, on a last one showing a session, and not on a last home", async () => {
    const { store, root } = await render(ThreeColumns)
    const offered = () =>
      [...host.querySelectorAll('.workspace-pane-header [aria-label^="Close Pane"]')].map(
        (button) => !button.hasAttribute("data-reserved"),
      )
    // And the pane's menu offers it alike: shown in a menu that is not modal,
    // as `pane-picture.test.tsx` shows it, for a modal one loads a second React.
    const menuOffers = async () => {
      const menu = document.createElement("div")
      document.body.append(menu)
      const menuRoot = createRoot(menu)
      await act(async () =>
        menuRoot.render(
          <Provider store={store}>
            <DropdownMenu open modal={false}>
              <DropdownMenuTrigger>…</DropdownMenuTrigger>
              <DropdownMenuContent>
                <PaneMenuItems
                  pane={store.getState().workspace.panes?.focused ?? 0}
                  sessionId=""
                  moves={false}
                  onChooseHeaderPicture={() => {}}
                />
              </DropdownMenuContent>
            </DropdownMenu>
          </Provider>,
        ),
      )
      const item = [...menu.ownerDocument.querySelectorAll('[role="menuitem"]')].find(
        (each) => each.textContent?.startsWith("Close Pane"),
      )
      const enabled = item ? !item.hasAttribute("data-disabled") : null
      await act(async () => menuRoot.unmount())
      menu.remove()
      return enabled
    }
    expect(offered()).toEqual([true, true])
    // jsdom runs animation frames on a timer. Stepping them keeps a busy
    // event loop from painting the closed box away before the assertion.
    const frames = controlledAnimationFrames()
    try {
      await act(async () => void store.dispatch(closePane()))
      // The closed pane's box stays through the frames a drop's copy and a
      // column title take, and it keeps the session it showed. The grid
      // paints the one pane after that.
      expect(
        [...host.querySelectorAll("article.workspace-pane")].map((pane) =>
          pane.getAttribute("aria-label"),
        ),
      ).toEqual(["Session a", "Session b"])
      expect(offered()).toEqual([true, true])
      await act(async () => frames.runFrame())
      await act(async () => frames.runFrame())
      expect(
        [...host.querySelectorAll("article.workspace-pane")].map((pane) =>
          pane.getAttribute("aria-label"),
        ),
      ).toEqual(["Session a", "Session b"])
      expect(offered()).toEqual([true, true])
      await act(async () => frames.runFrame())
    } finally {
      frames.restore()
    }
    expect(offered()).toEqual([true])
    expect(await menuOffers()).toBe(true)
    await act(async () => void store.dispatch(newSession()))
    expect(offered()).toEqual([false])
    expect(await menuOffers()).toBe(false)
    await act(async () => root.unmount())
  })
})

describe("a source removing a session", () => {
  it("keeps that session in its box until the box goes", async () => {
    // jsdom runs animation frames on a timer. Stepping them keeps a busy
    // event loop from painting the box away before the assertion.
    const frames = controlledAnimationFrames()
    try {
      const { store, root } = await render(ThreeColumns)
      const labels = () =>
        [...host.querySelectorAll("article.workspace-pane")].map((pane) =>
          pane.getAttribute("aria-label"),
        )
      expect(labels()).toEqual(["Session a", "Session b"])
      await act(async () => {
        store.dispatch(
          workspaceActions.sessionRemoved({
            sessionId: "b",
            revision: 2,
            draftId: "fresh",
          }),
        )
      })
      expect(selectSession(store.getState(), "b")).toBeUndefined()
      expect(labels()).toEqual(["Session a", "Session b"])
      await act(async () => frames.runFrame())
      await act(async () => frames.runFrame())
      expect(labels()).toEqual(["Session a", "Session b"])
      await act(async () => frames.runFrame())
      expect(labels()).toEqual(["Session a"])
      await act(async () => root.unmount())
    } finally {
      frames.restore()
    }
  })

  it("keeps an unsent reply in the box until the box goes", async () => {
    // The composer fills on a frame. Stepping that frame, and the ones
    // after the source removes the session, keeps the box from leaving
    // before the reply is read.
    const frames = controlledAnimationFrames()
    try {
      const { store, root } = await render(ThreeColumns)
      await act(async () => {
        store.dispatch(setComposerText({ sessionId: "b", text: "unsent reply" }))
      })
      const reply = () =>
        [...host.querySelectorAll("article.workspace-pane")].find(
          (pane) => pane.getAttribute("aria-label") === "Session b",
        )
      const textOf = (pane: Element | undefined) =>
        pane?.querySelector("textarea")?.value ?? ""
      const modelOf = (pane: Element | undefined) =>
        pane?.querySelector('[data-slot="model-level-picker-trigger"]')?.textContent ?? ""
      const accessOf = (pane: Element | undefined) =>
        pane?.querySelector("[data-access-mode]")?.getAttribute("data-access-mode") ?? ""
      for (let step = 0; step < 8 && textOf(reply()) !== "unsent reply"; step++)
        await act(async () => frames.runFrame())
      const model = modelOf(reply())
      const access = accessOf(reply())
      expect(textOf(reply())).toBe("unsent reply")
      expect(model.length).toBeGreaterThan(0)
      expect(access.length).toBeGreaterThan(0)
      await act(async () => {
        store.dispatch(
          workspaceActions.sessionRemoved({
            sessionId: "b",
            revision: 2,
            draftId: "fresh",
          }),
        )
      })
      expect(selectSession(store.getState(), "b")).toBeUndefined()
      expect(store.getState().workspace.composerText).not.toHaveProperty("b")
      expect(textOf(reply())).toBe("unsent reply")
      expect(modelOf(reply())).toBe(model)
      expect(accessOf(reply())).toBe(access)
      await act(async () => frames.runFrame())
      await act(async () => frames.runFrame())
      expect(textOf(reply())).toBe("unsent reply")
      expect(modelOf(reply())).toBe(model)
      expect(accessOf(reply())).toBe(access)
      await act(async () => frames.runFrame())
      expect(reply()).toBeUndefined()
      await act(async () => root.unmount())
    } finally {
      frames.restore()
    }
  })

  it("keeps a message still on its way until the box goes", async () => {
    // The conversation fills on a frame. The message has to be on screen
    // before the source removes the session, or the box has nothing to keep.
    const frames = controlledAnimationFrames()
    try {
      const { store, root } = await render(ThreeColumns)
      const pane = () =>
        [...host.querySelectorAll("article.workspace-pane")].find(
          (item) => item.getAttribute("aria-label") === "Session b",
        )
      for (let step = 0; step < 8 && !pane()?.querySelector("textarea"); step++)
        await act(async () => frames.runFrame())
      expect(pane()?.querySelector("textarea")).not.toBeNull()
      await act(async () => {
        store.dispatch(
          workspaceActions.messageSent({
            sessionId: "b",
            initiator: "person",
            message: {
              id: "m-out",
              role: "user",
              at: 1000,
              parts: [{ kind: "text", text: "still sending" }],
              delivery: { state: "sending" },
            },
          }),
        )
      })
      await act(async () => {
        store.dispatch(
          workspaceActions.sendFailed({
            sessionId: "b",
            messageId: "m-out",
            reason: "unavailable",
          }),
        )
      })
      const bubble = () => pane()?.querySelector('[data-role="user"]')
      // Said under the message now, not above the composer.
      const failure = () => pane()?.querySelector("[data-unsent].workspace-unsent")
      expect(bubble()?.textContent).toContain("still sending")
      expect(failure()).not.toBeNull()
      await act(async () => {
        store.dispatch(
          workspaceActions.sessionRemoved({
            sessionId: "b",
            revision: 2,
            draftId: "fresh",
          }),
        )
      })
      expect(store.getState().workspace.outbox).not.toHaveProperty("b")
      expect(bubble()?.textContent).toContain("still sending")
      expect(failure()).not.toBeNull()
      await act(async () => frames.runFrame())
      await act(async () => frames.runFrame())
      expect(bubble()?.textContent).toContain("still sending")
      expect(failure()).not.toBeNull()
      await act(async () => frames.runFrame())
      expect(pane()).toBeUndefined()
      await act(async () => root.unmount())
    } finally {
      frames.restore()
    }
  })

  it("keeps a failed read until the box goes", async () => {
    // The note has to be on screen before the source removes the session,
    // or the box has nothing to keep. The read never arrived, so the note
    // is the conversation.
    const frames = controlledAnimationFrames()
    try {
      const source = fakeSource()
      source.refuse("transcript", "unavailable")
      const store = testStore(source)
      await store.dispatch(loadWorkspace())
      await settle()
      store.dispatch(openBeside({ sessionId: "b" }))
      await settle()
      const root = createRoot(host)
      await act(async () =>
        root.render(
          <Provider store={store}>
            <ClockProvider now={() => 1000} elapsed={() => 1000}>
              <ThreeColumns hostKind="browser" browserSurface />
            </ClockProvider>
          </Provider>,
        ),
      )
      const pane = () =>
        [...host.querySelectorAll("article.workspace-pane")].find(
          (item) => item.getAttribute("aria-label") === "Session b",
        )
      const note = () => pane()?.querySelector(".workspace-transcript-note")
      for (let step = 0; step < 8 && !note(); step++)
        await act(async () => frames.runFrame())
      expect(note()?.textContent).toContain("Try Again")
      await act(async () => {
        store.dispatch(
          workspaceActions.sessionRemoved({
            sessionId: "b",
            revision: 2,
            draftId: "fresh",
          }),
        )
      })
      expect(store.getState().workspace.transcriptFailures).not.toHaveProperty("b")
      expect(note()?.textContent).toContain("Try Again")
      await act(async () => frames.runFrame())
      await act(async () => frames.runFrame())
      expect(note()?.textContent).toContain("Try Again")
      await act(async () => frames.runFrame())
      expect(pane()).toBeUndefined()
      await act(async () => root.unmount())
    } finally {
      frames.restore()
    }
  })

  it("keeps Stop until the box goes while a turn was running", async () => {
    // The turn has to be on screen before the source removes the session,
    // or the box has nothing to keep. Stop reads that turn.
    const frames = controlledAnimationFrames()
    try {
      const { store, root } = await render(ThreeColumns)
      const pane = () =>
        [...host.querySelectorAll("article.workspace-pane")].find(
          (item) => item.getAttribute("aria-label") === "Session b",
        )
      const send = () => pane()?.querySelector("button.desktop-send")
      const live = () => pane()?.querySelector(".workspace-live")
      for (let step = 0; step < 8 && !pane()?.querySelector("textarea"); step++)
        await act(async () => frames.runFrame())
      expect(pane()?.querySelector("textarea")).not.toBeNull()
      await act(async () => {
        store.dispatch(
          workspaceActions.transcriptLoaded({
            transcript: {
              sessionId: "b",
              messages: [],
              activity: { label: "Running cargo test", since: 1 },
              approvals: [],
              revision: 2,
            },
          }),
        )
      })
      expect(send()?.getAttribute("aria-label")).toBe("Stop")
      expect(live()?.textContent).toContain("Running cargo test")
      await act(async () => {
        store.dispatch(
          workspaceActions.sessionRemoved({
            sessionId: "b",
            revision: 2,
            draftId: "fresh",
          }),
        )
      })
      expect(store.getState().workspace.transcripts).not.toHaveProperty("b")
      expect(send()?.getAttribute("aria-label")).toBe("Stop")
      expect(live()?.textContent).toContain("Running cargo test")
      await act(async () => frames.runFrame())
      await act(async () => frames.runFrame())
      expect(send()?.getAttribute("aria-label")).toBe("Stop")
      expect(live()?.textContent).toContain("Running cargo test")
      await act(async () => frames.runFrame())
      expect(pane()).toBeUndefined()
      await act(async () => root.unmount())
    } finally {
      frames.restore()
    }
  })

  it("keeps a model change until the box goes", async () => {
    // The picker's note has to be on screen before the source removes the
    // session. The choice is already gone then.
    const frames = controlledAnimationFrames()
    try {
      const { store, root } = await render(ThreeColumns)
      const pane = () =>
        [...host.querySelectorAll("article.workspace-pane")].find(
          (item) => item.getAttribute("aria-label") === "Session b",
        )
      for (let step = 0; step < 8 && !pane()?.querySelector("textarea"); step++)
        await act(async () => frames.runFrame())
      expect(pane()?.querySelector("textarea")).not.toBeNull()
      const said = () =>
        pane()
          ?.querySelector('[data-slot="model-level-picker-trigger"]')
          ?.closest(".desktop-tip-anchor")
          ?.getAttribute("data-tooltip")
      const refused = "Model didn’t change. Choose again to try."
      const choice = {
        messageId: "message",
        model: opus,
        selection: { agent: "claude", modelId: opus.modelId },
        attempt: { method: "setModel" as const, requestId: "ask" },
      }
      await act(async () => {
        store.dispatch(
          workspaceActions.messageSent({
            sessionId: "b",
            initiator: "person",
            message: {
              id: choice.messageId,
              role: "user",
              selection: choice.selection,
              delivery: { state: "sending" },
              at: 1,
              parts: [{ kind: "text", text: "test" }],
            },
          }),
        )
        store.dispatch(
          workspaceActions.modelChoiceAsked({
            sessionId: "b",
            choice: { ...choice, state: "asking" },
          }),
        )
        store.dispatch(
          workspaceActions.modelChoiceSettled({
            sessionId: "b",
            choice: {
              ...choice,
              state: "refused",
              reason: "not-supported",
              code: "model_change_not_applied",
            },
          }),
        )
      })
      expect(said()).toBe(refused)
      await act(async () => {
        store.dispatch(
          workspaceActions.sessionRemoved({
            sessionId: "b",
            revision: 2,
            draftId: "fresh",
          }),
        )
      })
      expect(store.getState().workspace.modelChoices).not.toHaveProperty("b")
      expect(said()).toBe(refused)
      await act(async () => frames.runFrame())
      await act(async () => frames.runFrame())
      expect(said()).toBe(refused)
      await act(async () => frames.runFrame())
      expect(pane()).toBeUndefined()
      await act(async () => root.unmount())
    } finally {
      frames.restore()
    }
  })

  it("keeps an approval answer until the box goes", async () => {
    // The refusal has to be on the card before the source removes the session.
    // The answer is already gone then. A pending answer is that same value.
    const frames = controlledAnimationFrames()
    try {
      const { store, root } = await render(ThreeColumns)
      const pane = () =>
        [...host.querySelectorAll("article.workspace-pane")].find(
          (item) => item.getAttribute("aria-label") === "Session b",
        )
      const failure = () => pane()?.querySelector(".workspace-approval-failure")
      for (let step = 0; step < 8 && !pane()?.querySelector("textarea"); step++)
        await act(async () => frames.runFrame())
      expect(pane()?.querySelector("textarea")).not.toBeNull()
      await act(async () => {
        store.dispatch(
          workspaceActions.transcriptLoaded({
            transcript: {
              sessionId: "b",
              messages: [],
              activity: null,
              approvals: [
                {
                  id: "ap",
                  command: "cargo test",
                  reason: "Runs the tests.",
                  origin: { kind: "agent" },
                  options: [{ id: "deny", label: "Deny", choice: "deny" }],
                  ask: "tool",
                },
              ],
              revision: 2,
            },
          }),
        )
        store.dispatch(
          workspaceActions.approvalAnswering({
            sessionId: "b",
            approvalId: "ap",
            token: "answer",
          }),
        )
        store.dispatch(
          workspaceActions.approvalFailed({
            sessionId: "b",
            approvalId: "ap",
            token: "answer",
            reason: "unavailable",
          }),
        )
      })
      expect(failure()?.textContent).toBe("Nessa couldn’t confirm this just now.")
      await act(async () => {
        store.dispatch(
          workspaceActions.sessionRemoved({
            sessionId: "b",
            revision: 2,
            draftId: "fresh",
          }),
        )
      })
      expect(store.getState().workspace.answers).not.toHaveProperty("b")
      expect(failure()?.textContent).toBe("Nessa couldn’t confirm this just now.")
      await act(async () => frames.runFrame())
      await act(async () => frames.runFrame())
      expect(failure()?.textContent).toBe("Nessa couldn’t confirm this just now.")
      await act(async () => frames.runFrame())
      expect(pane()).toBeUndefined()
      await act(async () => root.unmount())
    } finally {
      frames.restore()
    }
  })
})

describe("a draft's close", () => {
  it("keeps the home and its unsent text until the box goes", async () => {
    // jsdom runs animation frames on a timer. Stepping them keeps a busy
    // event loop from painting the closed box away before the assertion.
    const { store, root } = await render(ThreeColumns)
    const frames = controlledAnimationFrames()
    try {
      let draftId = ""
      await act(async () => {
        draftId = store.dispatch(newSession({ beside: "right" })) ?? ""
      })
      if (!draftId) throw new Error("no draft")
      await act(async () => {
        store.dispatch(setComposerText({ sessionId: draftId, text: "unsent line" }))
      })
      const homes = () =>
        [...host.querySelectorAll("article.workspace-pane")].map((pane) => ({
          label: pane.getAttribute("aria-label"),
          home: pane.querySelector(".workspace-pane-home") !== null,
          text: pane.querySelector("textarea")?.value ?? "",
        }))
      const showing = () => homes().find((pane) => pane.text === "unsent line")
      for (let step = 0; step < 8 && !showing(); step++)
        await act(async () => frames.runFrame())
      expect(showing()).toEqual({ label: "New session", home: true, text: "unsent line" })
      const pane = store.getState().workspace.panes
      const draftPane = pane
        ? panesOf(pane).find((item) => shownBy(item) === draftId)
        : undefined
      if (!draftPane) throw new Error("draft pane missing")
      await act(async () => void store.dispatch(closePane({ pane: draftPane.key })))
      expect(store.getState().workspace.drafts).not.toHaveProperty(draftId)
      expect(store.getState().workspace.composerText).not.toHaveProperty(draftId)
      expect(showing()).toEqual({ label: "New session", home: true, text: "unsent line" })
      await act(async () => frames.runFrame())
      await act(async () => frames.runFrame())
      expect(showing()).toEqual({ label: "New session", home: true, text: "unsent line" })
      await act(async () => frames.runFrame())
      expect(showing()).toBeUndefined()
      await act(async () => root.unmount())
    } finally {
      frames.restore()
    }
  })
})

describe("a review notice opens its conversation", () => {
  const notices = waitingReviewNotices({ show() {}, clear() {} })
  const waitingIn = (conversationId: string) => ({
    conversationId,
    executionId: "turn",
    permissionId: "p1",
    tool: "Bash",
  })
  afterEach(() => notices.apply([]))

  async function shell() {
    const store = testStore()
    const root = createRoot(host)
    await act(async () =>
      root.render(
        <Provider store={store}>
          <ClockProvider now={() => 1000} elapsed={() => 1000}>
            <ThreeColumns hostKind="browser" browserSurface />
          </ClockProvider>
        </Provider>,
      ),
    )
    const shown = () =>
      store
        .getState()
        .workspace.panes?.columns.flatMap((column) => column.panes.map(shownBy))
    const load = () =>
      act(async () => {
        await store.dispatch(loadWorkspace())
        await settle()
      })
    return { store, root, shown, load }
  }

  it("once the list holds it, when the notice came first", async () => {
    // The gateway can send a waiting review before the list that names its
    // conversation: the click is kept until the list has it.
    notices.apply([waitingIn("b")])
    const { store, root, shown, load } = await shell()
    const before = shown()
    await act(async () => {
      window.dispatchEvent(openReviewEvent("b"))
    })
    expect(shown()).toEqual(before)
    await load()
    expect(shown()).toContain("b")
    // Opened once: a later list change does not open it again.
    store.dispatch(openBeside({ sessionId: "a" }))
    const after = shown()
    await load()
    expect(shown()).toEqual(after)
    await act(async () => root.unmount())
  })

  it("not once no review waits there any more", async () => {
    notices.apply([waitingIn("b")])
    const { root, shown, load } = await shell()
    await act(async () => {
      window.dispatchEvent(openReviewEvent("b"))
    })
    // Answered elsewhere before the list held it: nothing is left to show.
    notices.apply([])
    await load()
    expect(shown()).not.toContain("b")
    await act(async () => root.unmount())
  })
})

describe("a spare sidebar fold paints before the boxes, and the list keeps its measure", () => {
  let sheet: HTMLStyleElement
  beforeEach(() => {
    sheet = document.createElement("style")
    const path = "../source-list/source-list.css"
    sheet.textContent = readFileSync(new URL(path, import.meta.url), "utf8")
    document.head.append(sheet)
  })
  afterEach(() => sheet.remove())
  const narrow = { width: 500, height: 800, spare: 240 }

  it.each([false, true])(
    "keeps the sidebar's tree through the fold and releases the list measure after the boxes (replacement=%s)",
    async (replace) => {
      const frames = controlledAnimationFrames()
      const width = window.innerWidth
      Object.defineProperty(window, "innerWidth", { configurable: true, value: 1000 })
      const store = testStore(undefined, () => narrow)
      try {
        await store.dispatch(loadWorkspace())
        await settle()
        const root = createRoot(host)
        await act(async () =>
          root.render(
            <Provider store={store}>
              <ClockProvider now={() => 1000} elapsed={() => 1000}>
                <ThreeColumns hostKind="browser" browserSurface />
              </ClockProvider>
            </Provider>,
          ),
        )
        const drain = async () => {
          for (let frame = 0; frame < 8 && frames.pending() > 0; frame++)
            await act(async () => frames.runFrame())
        }
        await drain()
        const sidebar = () => host.querySelector<HTMLElement>(".workspace")
        const list = () => host.querySelector<HTMLElement>("#workspace-sidebar")
        const position = () => {
          const element = list()
          if (!element) throw new Error("missing painted sidebar")
          return getComputedStyle(element).position
        }
        expect(sidebar()?.getAttribute("data-sidebar")).toBe("open")
        expect(sidebar()?.hasAttribute("data-folding")).toBe(false)
        expect(position()).toBe("relative")
        expect(list()?.hasAttribute("inert")).toBe(false)
        await act(async () => {
          store.dispatch(openBeside({ sessionId: "c" }))
        })
        expect(store.getState().workspace.chrome.sidebar.folded).toBe(true)
        expect(sidebar()?.getAttribute("data-sidebar")).toBe("open")
        expect(list()?.hasAttribute("inert")).toBe(false)
        expect(
          host.querySelector(".workspace-window")?.getAttribute("data-sidebar"),
        ).toBe("open")
        await act(async () => frames.runFrame())
        expect(sidebar()?.getAttribute("data-sidebar")).toBe("open")
        expect(list()?.hasAttribute("inert")).toBe(false)
        expect(sidebar()?.hasAttribute("data-spare-held")).toBe(true)
        expect(sidebar()?.hasAttribute("data-list-held")).toBe(true)
        await act(async () => frames.runFrame())
        expect(sidebar()?.getAttribute("data-sidebar")).toBe("closed")
        expect(sidebar()?.hasAttribute("data-folding")).toBe(true)
        expect(position()).toBe("relative")
        expect(list()?.hasAttribute("inert")).toBe(false)
        expect(sidebar()?.hasAttribute("data-spare-held")).toBe(true)
        expect(sidebar()?.hasAttribute("data-list-held")).toBe(true)
        expect(
          host.querySelector(".workspace-window")?.getAttribute("data-sidebar"),
        ).toBe("closed")
        if (replace) {
          await act(async () => {
            store.dispatch(openBeside({ sessionId: "d" }))
          })
          for (let frame = 0; frame < 2; frame++) {
            await act(async () => frames.runFrame())
            expect(sidebar()?.getAttribute("data-sidebar")).toBe("closed")
            expect(sidebar()?.hasAttribute("data-folding")).toBe(true)
            expect(position()).toBe("relative")
            expect(sidebar()?.hasAttribute("data-spare-held")).toBe(true)
          }
        }
        await act(async () => frames.runFrame())
        // The boxes and the folded window land together. The list's measure
        // is still the one it had. The sidebar is hidden from assistive tech
        // and parks (inert) once its slide has started (`parked.ts`).
        expect(sidebar()?.hasAttribute("data-spare-held")).toBe(false)
        expect(sidebar()?.hasAttribute("data-folding")).toBe(false)
        expect(position()).toBe("absolute")
        expect(list()?.getAttribute("aria-hidden")).toBe("true")
        expect(list()?.hasAttribute("inert")).toBe(false)
        expect(sidebar()?.hasAttribute("data-list-held")).toBe(true)
        await act(async () => frames.runFrame())
        // Scene text returns on the frame after the boxes. The list's measure
        // is still the one it had. With no slide in a test DOM, the sidebar
        // parks on this frame.
        expect(sidebar()?.hasAttribute("data-spare-held")).toBe(false)
        expect(list()?.hasAttribute("inert")).toBe(true)
        expect(list()?.hasAttribute("data-parked")).toBe(true)
        expect(sidebar()?.hasAttribute("data-list-held")).toBe(true)
        await act(async () => frames.runFrame())
        expect(list()?.hasAttribute("inert")).toBe(true)
        expect(sidebar()?.hasAttribute("data-list-held")).toBe(false)
        await act(async () => root.unmount())
      } finally {
        frames.restore()
        Object.defineProperty(window, "innerWidth", { configurable: true, value: width })
      }
    },
  )

  it("keeps the list measure when a column change reverses after the boxes paint", async () => {
    const frames = controlledAnimationFrames()
    const width = window.innerWidth
    Object.defineProperty(window, "innerWidth", { configurable: true, value: 1000 })
    const store = testStore(undefined, () => narrow)
    try {
      await store.dispatch(loadWorkspace())
      await settle()
      const root = createRoot(host)
      await act(async () =>
        root.render(
          <Provider store={store}>
            <ClockProvider now={() => 1000} elapsed={() => 1000}>
              <ThreeColumns hostKind="browser" browserSurface />
            </ClockProvider>
          </Provider>,
        ),
      )
      for (let frame = 0; frame < 8 && frames.pending() > 0; frame++)
        await act(async () => frames.runFrame())
      const sidebar = () => host.querySelector<HTMLElement>(".workspace")
      await act(async () => {
        store.dispatch(openBeside({ sessionId: "c" }))
      })
      await act(async () => frames.runFrame())
      await act(async () => frames.runFrame())
      await act(async () => frames.runFrame())
      expect(sidebar()?.hasAttribute("data-spare-held")).toBe(false)
      expect(sidebar()?.hasAttribute("data-list-held")).toBe(true)
      expect(sidebar()?.getAttribute("data-sidebar")).toBe("closed")
      await act(async () => {
        store.dispatch(closePane())
      })
      // The next frame is the one that used to drop the hold, because the
      // list's painted count was still the original one.
      await act(async () => frames.runFrame())
      expect(sidebar()?.getAttribute("data-sidebar")).toBe("closed")
      expect(sidebar()?.hasAttribute("data-list-held")).toBe(true)
      await act(async () => frames.runFrame())
      await act(async () => frames.runFrame())
      await act(async () => frames.runFrame())
      expect(sidebar()?.hasAttribute("data-list-held")).toBe(true)
      await act(async () => frames.runFrame())
      expect(sidebar()?.hasAttribute("data-list-held")).toBe(false)
      await act(async () => root.unmount())
    } finally {
      frames.restore()
      Object.defineProperty(window, "innerWidth", { configurable: true, value: width })
    }
  })

  it("drops a list hold when the shape returns before the next frame", async () => {
    const frames = controlledAnimationFrames()
    const width = window.innerWidth
    Object.defineProperty(window, "innerWidth", { configurable: true, value: 1000 })
    const store = testStore(undefined, () => narrow)
    try {
      await store.dispatch(loadWorkspace())
      await settle()
      const root = createRoot(host)
      await act(async () =>
        root.render(
          <Provider store={store}>
            <ClockProvider now={() => 1000} elapsed={() => 1000}>
              <ThreeColumns hostKind="browser" browserSurface />
            </ClockProvider>
          </Provider>,
        ),
      )
      const drain = async () => {
        for (let frame = 0; frame < 8 && frames.pending() > 0; frame++)
          await act(async () => frames.runFrame())
      }
      await drain()
      await act(async () => {
        store.dispatch(openBeside({ sessionId: "c" }))
      })
      await drain()
      const sidebar = () => host.querySelector<HTMLElement>(".workspace")
      expect(sidebar()?.hasAttribute("data-list-held")).toBe(false)
      const panes = store.getState().workspace.panes
      if (!panes) throw new Error("no panes")
      const keys = panesOf(panes).map((pane) => pane.key)
      const [first, second] = keys
      if (first === undefined || second === undefined) throw new Error("one pane")
      const shape = layoutShape(panes)
      // The swap queues the hold. The swap back lands before that frame.
      await act(async () => {
        store.dispatch(movePane({ pane: first, target: second, zone: "center" }))
      })
      await act(async () => {
        store.dispatch(movePane({ pane: first, target: second, zone: "center" }))
      })
      const restored = store.getState().workspace.panes
      if (!restored) throw new Error("no panes")
      expect(layoutShape(restored)).toBe(shape)
      expect(sidebar()?.hasAttribute("data-list-held")).toBe(false)
      await act(async () => frames.runFrame())
      expect(sidebar()?.hasAttribute("data-list-held")).toBe(false)
      await drain()
      expect(sidebar()?.hasAttribute("data-list-held")).toBe(false)
      await act(async () => root.unmount())
    } finally {
      frames.restore()
      Object.defineProperty(window, "innerWidth", { configurable: true, value: width })
    }
  })

  it("folds a sidebar the person closes before paint", async () => {
    const frames = controlledAnimationFrames()
    const store = testStore()
    try {
      await store.dispatch(loadWorkspace())
      await settle()
      const root = createRoot(host)
      await act(async () =>
        root.render(
          <Provider store={store}>
            <ClockProvider now={() => 1000} elapsed={() => 1000}>
              <ThreeColumns hostKind="browser" browserSurface />
            </ClockProvider>
          </Provider>,
        ),
      )
      for (let frame = 0; frame < 8 && frames.pending() > 0; frame++)
        await act(async () => frames.runFrame())
      await act(async () => {
        store.dispatch(toggleSidebar())
      })
      expect(host.querySelector(".workspace")?.getAttribute("data-sidebar")).toBe(
        "closed",
      )
      // The fold waits for no frame. The one frame queued is the park's,
      // after the fold's style has applied (`parked.ts`).
      const aside = host.querySelector<HTMLElement>("#workspace-sidebar")
      expect(aside?.getAttribute("aria-hidden")).toBe("true")
      expect(aside?.hasAttribute("inert")).toBe(false)
      expect(frames.pending()).toBe(1)
      await act(async () => frames.runFrame())
      expect(aside?.hasAttribute("inert")).toBe(true)
      expect(aside?.hasAttribute("data-parked")).toBe(true)
      expect(frames.pending()).toBe(0)
      await act(async () => root.unmount())
    } finally {
      frames.restore()
    }
  })
})

describe("a spare hold retains only the sidebar row already painted", () => {
  let sheet: HTMLStyleElement
  beforeEach(() => {
    sheet = document.createElement("style")
    const path = "../source-list/source-list.css"
    sheet.textContent = readFileSync(new URL(path, import.meta.url), "utf8")
    document.head.append(sheet)
  })
  afterEach(() => sheet.remove())

  for (const [name, Layout] of [
    ["columns", ThreeColumns],
    ["sidebar", SessionsInSidebar],
  ] as const)
    for (const change of ["swap", "split"] as const)
      for (const peek of [false, true])
        it(`${name}: a closed sidebar stays outside the row through ${change}${peek ? " with peek" : ""}`, async () => {
          const frames = controlledAnimationFrames()
          let root: Root | undefined
          try {
            const rendered = await render(Layout)
            root = rendered.root
            const { store } = rendered
            const drain = async () => {
              for (let frame = 0; frame < 8; frame++)
                await act(async () => frames.runFrame())
            }
            await drain()
            if (store.getState().workspace.chrome.sidebar.open)
              await act(async () => {
                store.dispatch(toggleSidebar({ open: false }))
              })
            await drain()
            const workspace = host.querySelector<HTMLElement>("[data-workspace]")
            const sidebar = host.querySelector<HTMLElement>(".workspace-sidebar")
            if (!workspace || !sidebar) throw new Error("missing workspace sidebar")
            expect(workspace.dataset.sidebar).toBe("closed")
            expect(workspace.hasAttribute("data-folding")).toBe(false)
            workspace.toggleAttribute("data-peek", peek)
            const panes = store.getState().workspace.panes
            if (!panes) throw new Error("no panes to rearrange")
            const [first, second] = panesOf(panes)
            if (!first || !second) throw new Error("swap needs two panes")
            await act(async () => {
              if (change === "swap")
                store.dispatch(
                  movePane({ pane: first.key, target: second.key, zone: "center" }),
                )
              else store.dispatch(newSession({ beside: "right" }))
            })
            let held = false
            for (let frame = 0; frame < 7; frame++) {
              await act(async () => frames.runFrame())
              held ||= workspace.hasAttribute("data-spare-held")
              expect(workspace.hasAttribute("data-folding")).toBe(false)
              expect(getComputedStyle(sidebar).position, `frame ${frame}`).toBe(
                "absolute",
              )
            }
            expect(held).toBe(true)
            expect(workspace.hasAttribute("data-spare-held")).toBe(false)
            const keys = [...host.querySelectorAll("[data-pane-key]")].map((pane) =>
              pane.getAttribute("data-pane-key"),
            )
            expect(keys).toHaveLength(change === "swap" ? 2 : 3)
          } finally {
            if (root) await act(async () => root?.unmount())
            frames.restore()
          }
        })
})

it("does not acquire a folding row when mounted after the sidebar already closed", async () => {
  const frames = controlledAnimationFrames()
  const store = testStore()
  const workspace = document.createElement("main")
  workspace.className = "workspace"
  workspace.toggleAttribute("data-spare-held", true)
  document.body.append(workspace)
  let root: Root | undefined
  try {
    await store.dispatch(loadWorkspace())
    await store.dispatch(toggleSidebar({ open: false }))
    root = createRoot(host)
    await act(async () =>
      root?.render(
        <Provider store={store}>
          <FoldMark root={{ current: workspace }} />
        </Provider>,
      ),
    )
    expect(workspace.dataset.sidebar).toBe("closed")
    expect(workspace.hasAttribute("data-spare-held")).toBe(true)
    expect(workspace.hasAttribute("data-folding")).toBe(false)
  } finally {
    if (root) await act(async () => root?.unmount())
    workspace.remove()
    frames.restore()
  }
})
