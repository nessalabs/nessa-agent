// @vitest-environment jsdom
/**
 * Settings as a surface: modal over the window, handing focus back to what
 * opened it; its sidebar folded for room and back with it, the person's
 * choice winning; and no control that does nothing looking as if it works.
 */
import { act, useState } from "react"
import { createRoot, type Root } from "react-dom/client"
import { Provider } from "react-redux"
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest"
import { ClockProvider } from "../../../clock"
import { chordEvent } from "../../model/keyboard"
import { settingsCategories } from "../model/settings-catalogue"
import { settingsTabPages } from "./settings-tabs"
import { SettingsHost } from "./settings-view"
import { testStore } from "../../workspace/testing"

// The platform the window read, as each test says: a Mac unless it says otherwise.
const platform = vi.hoisted(() => ({ mac: true }))
vi.mock("../../adapters/platform", () => ({
  get isMac() {
    return platform.mac
  },
}))

let root: Root
let host: HTMLDivElement

beforeEach(() => {
  ;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true
  Object.assign(globalThis, {
    ResizeObserver: class {
      observe() {}
      disconnect() {}
    },
  })
  Element.prototype.scrollTo ??= () => {}
  window.matchMedia ??= ((query: string) => ({
    matches: false,
    media: query,
    addEventListener() {},
    removeEventListener() {},
  })) as unknown as typeof window.matchMedia
  host = document.createElement("div")
  document.body.append(host)
  root = createRoot(host)
})

afterEach(async () => {
  await act(async () => root.unmount())
  host.remove()
  platform.mac = true
  vi.unstubAllGlobals()
})

let setOpen: (open: boolean) => void = () => {}

function Harness() {
  const [open, set] = useState(false)
  setOpen = set
  return (
    <>
      <button type="button" data-opener>
        Open Settings
      </button>
      <SettingsHost
        hostKind="browser"
        browserSurface
        open={open}
        onClose={() => set(false)}
      />
    </>
  )
}

async function mount(width = 1440) {
  Object.defineProperty(window, "innerWidth", { value: width, configurable: true })
  await act(async () =>
    root.render(
      <Provider store={testStore()}>
        <ClockProvider now={() => 1000} elapsed={() => 1000}>
          <Harness />
        </ClockProvider>
      </Provider>,
    ),
  )
}

const settings = () => document.querySelector<HTMLElement>(".settings")
const resize = (width: number) =>
  act(async () => {
    Object.defineProperty(window, "innerWidth", { value: width, configurable: true })
    window.dispatchEvent(new Event("resize"))
  })

describe("Settings over the window", () => {
  it("hands focus back to what opened it when it closes", async () => {
    await mount()
    const opener = host.querySelector<HTMLElement>("[data-opener]")
    opener?.focus()
    await act(async () => setOpen(true))
    expect(document.activeElement).toBe(settings())
    await act(async () => setOpen(false))
    expect(document.activeElement).toBe(opener)
  })

  it("folds its sidebar in a narrow window, and brings it back when the room returns", async () => {
    await mount(550)
    await act(async () => setOpen(true))
    expect(settings()?.dataset.sidebar).toBe("closed")
    await resize(1440)
    expect(settings()?.dataset.sidebar).toBe("open")
  })

  it("lets the person show the folded sidebar at any width, and keeps one they hid hidden", async () => {
    await mount(550)
    await act(async () => setOpen(true))
    const toggle = document.querySelector<HTMLButtonElement>(".settings-titlebar-button")
    await act(async () => toggle?.click())
    expect(settings()?.dataset.sidebar).toBe("open")
    await act(async () => toggle?.click())
    await resize(1440)
    expect(settings()?.dataset.sidebar).toBe("closed")
  })
})

describe("the keys Settings names", () => {
  for (const [mac, sidebar, sessionList, open] of [
    [true, "⌘B", "⌥⌘S", "⌘,"],
    [false, "Ctrl+B", "Ctrl+Alt+S", "Ctrl+,"],
  ] as const)
    it(`writes them as ${mac ? "a Mac" : "elsewhere"} does, and takes the key it names`, async () => {
      platform.mac = mac
      await mount()
      await act(async () => setOpen(true))
      const toggle = document.querySelector<HTMLButtonElement>(
        ".settings-titlebar-button",
      )
      expect(toggle?.getAttribute("aria-label")).toBe(`Hide Sidebar (${sidebar})`)
      // The key the label names is the key that works.
      await act(async () => {
        window.dispatchEvent(
          new KeyboardEvent("keydown", {
            ...chordEvent({ code: "KeyB", command: true }, mac),
            bubbles: true,
          }),
        )
      })
      expect(settings()?.dataset.sidebar).toBe("closed")
      await act(async () =>
        root.render(
          <Provider store={testStore()}>
            {(() => {
              const Keyboard = settingsTabPages.keyboard
              return <Keyboard />
            })()}
          </Provider>,
        ),
      )
      const keys = [...host.querySelectorAll(".settings-kbd")].map(
        (kbd) => kbd.textContent,
      )
      expect(keys).toContain(sessionList)
      expect(keys).toContain(open)
    })
})

describe("Advanced", () => {
  const navItem = (label: string) =>
    [...document.querySelectorAll<HTMLButtonElement>(".settings-nav-item")].find(
      (item) => item.textContent?.trim() === label,
    )
  const tabNames = () =>
    [...document.querySelectorAll('.settings-tabs [role="tab"]')].map((tab) =>
      tab.textContent?.trim(),
    )

  it("sits in the sidebar just before About, with its icon", async () => {
    await mount()
    await act(async () => setOpen(true))
    const items = [...document.querySelectorAll(".settings-nav-item")].map((item) =>
      item.textContent?.trim(),
    )
    expect(items.slice(-2)).toEqual(["Advanced", "About"])
    expect(navItem("Advanced")?.querySelector("svg.settings-nav-icon")).not.toBeNull()
  })

  const openTab = (name: string) =>
    act(async () =>
      [...document.querySelectorAll<HTMLButtonElement>('[role="tab"]')]
        .find((tab) => tab.textContent?.trim() === name)
        ?.click(),
    )

  it("opens on Mode: Simple, until Advanced mode lists the features to choose", async () => {
    localStorage.removeItem("nessa.desktop.app-mode")
    try {
      await mount()
      await act(async () => setOpen(true))
      await act(async () => navItem("Advanced")?.click())
      // Mode first, then Experimental and Setup.
      expect(tabNames()).toEqual(["Mode", "Experimental", "Setup"])
      const panel = () => document.querySelector("#settings-panel")
      const switches = () => [
        ...(panel()?.querySelectorAll<HTMLButtonElement>('[role="switch"]') ?? []),
      ]
      // Simple: one switch, no features to choose, and no Terminal anywhere.
      expect(panel()?.textContent).toContain("Advanced mode")
      expect(switches().map((each) => each.getAttribute("aria-checked"))).toEqual([
        "false",
      ])
      expect(panel()?.querySelector("[data-feature]")).toBeNull()
      expect(navItem("Terminal")).toBeUndefined()
      await act(async () => switches()[0]?.click())
      // Advanced: every feature, with Advanced's default, and Terminal back.
      const features = () =>
        [...(panel()?.querySelectorAll<HTMLElement>("[data-feature]") ?? [])].map(
          (each) => [
            each.dataset.feature,
            each.querySelector('[role="switch"]')?.getAttribute("aria-checked"),
          ],
        )
      expect(features()).toEqual([
        ["simplified-composer", "false"],
        ["terminal-settings", "true"],
      ])
      expect(navItem("Terminal")).toBeDefined()
      const pick = panel()?.querySelector<HTMLButtonElement>(
        '[data-feature="simplified-composer"] [role="switch"]',
      )
      expect(pick?.closest("[data-feature]")?.textContent).toContain(
        "Simplified composer",
      )
      await act(async () => pick?.click())
      expect(pick?.getAttribute("aria-checked")).toBe("true")
      expect(
        JSON.parse(localStorage.getItem("nessa.desktop.app-mode") ?? "null"),
      ).toEqual({
        mode: "advanced",
        picks: { "simplified-composer": true },
      })
      // Terminal settings off: the category goes from the sidebar too.
      await act(async () =>
        panel()
          ?.querySelector<HTMLButtonElement>(
            '[data-feature="terminal-settings"] [role="switch"]',
          )
          ?.click(),
      )
      expect(navItem("Terminal")).toBeUndefined()
      // Simple again: the list goes, and the picks are kept for next time.
      await act(async () => switches()[0]?.click())
      expect(panel()?.querySelector("[data-feature]")).toBeNull()
      expect(
        JSON.parse(localStorage.getItem("nessa.desktop.app-mode") ?? "null"),
      ).toEqual({
        mode: "simple",
        picks: { "simplified-composer": true, "terminal-settings": false },
      })
    } finally {
      localStorage.removeItem("nessa.desktop.app-mode")
    }
  })

  it("shows its Experimental tab, with the previews on offer", async () => {
    await mount()
    await act(async () => setOpen(true))
    await act(async () => navItem("Advanced")?.click())
    expect(document.querySelector("#settings-heading")?.textContent).toBe("Advanced")
    expect(document.querySelector(".settings-dek")).toBeNull()
    await openTab("Experimental")
    // Each preview is a switch, off until turned on.
    const panel = document.querySelector("#settings-panel")
    expect(panel?.textContent).toContain("Subagents")
    expect(panel?.textContent).toContain(
      "A panel of the agents a conversation put to work.",
    )
    expect(panel?.textContent).toContain("Side rail")
    const [subagents, rail] = [
      ...(panel?.querySelectorAll<HTMLButtonElement>('[role="switch"]') ?? []),
    ]
    expect(subagents?.getAttribute("aria-checked")).toBe("true")
    // The side rail is off until turned on.
    expect(rail?.getAttribute("aria-checked")).toBe("false")
    expect(panel?.querySelectorAll("button, input, [role='switch']").length).toBe(2)
    await act(async () => subagents?.click())
    expect(subagents?.getAttribute("aria-checked")).toBe("false")
  })
})

describe("Privacy & Permissions", () => {
  it("keeps common access controls on Access and offers hooks on their own tab", async () => {
    vi.stubGlobal("Notification", { permission: "default", requestPermission: vi.fn() })
    await mount()
    await act(async () => setOpen(true))
    const privacy = [
      ...document.querySelectorAll<HTMLButtonElement>(".settings-nav-item"),
    ].find((item) => item.textContent?.trim() === "Privacy & Permissions")
    expect(privacy).toBeDefined()
    await act(async () => privacy?.click())
    expect(
      document.querySelector('[role="tab"][aria-selected="true"]')?.textContent,
    ).toBe("Access")
    for (const id of ["remembered-rules", "review-notices"])
      expect(document.querySelector(`[data-setting="${id}"]`), id).not.toBeNull()
    for (const id of ["claude-native-hooks", "codex-native-hooks"])
      expect(document.querySelector(`[data-setting="${id}"]`), id).toBeNull()
    const hooks = [...document.querySelectorAll<HTMLButtonElement>('[role="tab"]')].find(
      (tab) => tab.textContent?.trim() === "Native hooks",
    )
    expect(hooks).toBeDefined()
    await act(async () => hooks?.click())
    for (const id of ["claude-native-hooks", "codex-native-hooks"]) {
      const row = document.querySelector(`[data-setting="${id}"]`)
      expect(row, id).not.toBeNull()
      expect(row?.hasAttribute("data-disabled"), id).toBe(true)
      expect(row?.querySelector('[role="switch"]'), id).toBeNull()
    }
    expect(document.querySelector('[data-setting="remembered-rules"]')).toBeNull()
    expect(document.querySelector("#settings-panel")?.textContent).toContain(
      "Hooks can approve or change tool calls without asking",
    )
  })
})

describe("what Settings offers", () => {
  it("offers no control that would do nothing", async () => {
    const tabs = settingsCategories.flatMap((category) =>
      category.tabs.map((tab) => tab.id),
    )
    await act(async () =>
      root.render(
        <ClockProvider now={() => 1000} elapsed={() => 1000}>
          <Provider store={testStore()}>
            {tabs.map((tab) => {
              const Page = settingsTabPages[tab]
              return <Page key={tab} />
            })}
          </Provider>
        </ClockProvider>,
      ),
    )
    // Every control can be used, outside a layout it does not apply in (the
    // kit's disabled row, `data-disabled`) or a card with no gateway (`data-pending`).
    const available = [
      ...host.querySelectorAll("[data-setting]:not([data-pending], [data-disabled])"),
    ]
    expect(
      available.every((row) => row.querySelectorAll("button:disabled").length === 0),
    ).toBe(true)
  })

  it("never titles a group as its page or its tab is named, so no word shows twice at once", async () => {
    const pages = settingsCategories.flatMap((category) =>
      category.tabs.map((tab) => ({
        category: category.label,
        tab: tab.label,
        id: tab.id,
      })),
    )
    for (const { category, tab, id } of pages) {
      const Page = settingsTabPages[id]
      await act(async () =>
        root.render(
          <ClockProvider now={() => 1000} elapsed={() => 1000}>
            <Provider store={testStore()}>
              <Page />
            </Provider>
          </ClockProvider>,
        ),
      )
      // A title kept for assistive technology only is not on screen.
      const titles = [
        ...host.querySelectorAll('.settings-group:not([data-title="hidden"]) > h2'),
      ].map((title) => title.textContent?.trim())
      expect(titles, id).not.toContain(category)
      expect(titles, id).not.toContain(tab)
    }
  })

  for (const [layout, applies] of [
    ["columns", true],
    ["sidebar", true],
  ] as const)
    it(`enables the side rail's switch in ${layout}`, async () => {
      const kept = new Map<string, string>([["nessa.desktop.workspace-layout", layout]])
      const storage = Object.getOwnPropertyDescriptor(window, "localStorage")
      Object.defineProperty(window, "localStorage", {
        configurable: true,
        value: {
          getItem: (key: string) => kept.get(key) ?? null,
          setItem: (key: string, value: string) => void kept.set(key, value),
          removeItem: (key: string) => void kept.delete(key),
        },
      })
      try {
        const Page = settingsTabPages.experimental
        await act(async () =>
          root.render(
            <Provider store={testStore()}>
              <Page />
            </Provider>,
          ),
        )
        const row = host.querySelector('[data-setting="side-rail"]')
        const toggle = row?.querySelector<HTMLButtonElement>('[role="switch"]')
        expect(toggle?.disabled).toBe(!applies)
      } finally {
        if (storage) Object.defineProperty(window, "localStorage", storage)
        else Reflect.deleteProperty(window, "localStorage")
      }
    })

  // The session list is drawn only in three columns: its settings do
  // nothing elsewhere, so there they are disabled and say where they apply.
  const sessionList = ["show-session-list", "running-first"] as const
  for (const [layout, applies] of [
    ["columns", true],
    ["sidebar", false],
  ] as const)
    it(`${applies ? "enables" : "disables, saying where they apply,"} the session list's settings in ${layout}`, async () => {
      // The layout as the window stored it (jsdom here keeps no storage of its own).
      const kept = new Map<string, string>([["nessa.desktop.workspace-layout", layout]])
      const storage = Object.getOwnPropertyDescriptor(window, "localStorage")
      Object.defineProperty(window, "localStorage", {
        configurable: true,
        value: {
          getItem: (key: string) => kept.get(key) ?? null,
          setItem: (key: string, value: string) => void kept.set(key, value),
          removeItem: (key: string) => void kept.delete(key),
        },
      })
      try {
        await act(async () =>
          root.render(
            <Provider store={testStore()}>
              {[settingsTabPages.layout, settingsTabPages.sessions].map((Page, index) => (
                <Page key={index} />
              ))}
            </Provider>,
          ),
        )
        for (const id of sessionList) {
          const row = host.querySelector(`[data-setting="${id}"]`)
          const toggle = row?.querySelector<HTMLButtonElement>('[role="switch"]')
          expect(toggle, id).not.toBeNull()
          expect(toggle?.disabled, id).toBe(!applies)
          expect(row?.textContent?.includes("Three columns only"), id).toBe(!applies)
        }
      } finally {
        if (storage) Object.defineProperty(window, "localStorage", storage)
        else Reflect.deleteProperty(window, "localStorage")
      }
    })
})
