// @vitest-environment jsdom
import { pickedCommands } from "../../installed-apps/adapters/picked-commands"
import { act, useContext, useState } from "react"
import { createRoot, type Root } from "react-dom/client"
import { Provider } from "react-redux"
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest"
import { ClockProvider } from "../../../clock"
import { chordEvent } from "../../model/keyboard"
import { searchSettings, settingsCategories } from "../model/settings-catalogue"
import { settingsCategoryPages } from "./settings-tabs"
import {
  openSettings,
  openSettingsAbout,
  SettingsHost,
  useSettingsOpening,
} from "./settings-view"
import { Dialog } from "@nessa-ui/react/dialog"
import { desktopEventBus } from "../../adapters/desktop-event-bus"
import { LaunchSourcesProvider } from "./settings-wiring"
import { testStore } from "../../workspace/testing"
import type { CheckedAppPackage, InstalledPlugin } from "@nessa/client/internal"
import {
  InstalledAppsContext,
  InstalledAppsProvider,
  type InstalledAppsContextValue,
} from "../../installed-apps/ui/installed-apps-context"
import { unownedAppChanges } from "../../installed-apps/ui/use-app-changes-owner"
import type { InstalledAppsGateway } from "../../installed-apps/adapters/installed-apps-gateway"
import { wholeAppView } from "../../installed-apps/model/app-views"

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
  Element.prototype.scrollIntoView ??= () => {}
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

function Opening() {
  const { open, at, opened, close } = useSettingsOpening()
  return (
    <SettingsHost
      hostKind="browser"
      browserSurface
      open={open}
      opened={opened}
      {...at}
      onClose={close}
    />
  )
}

async function mount(width = 1440, child = <Harness />) {
  Object.defineProperty(window, "innerWidth", { value: width, configurable: true })
  await act(async () =>
    root.render(
      <Provider store={testStore()}>
        <ClockProvider now={() => 1000} elapsed={() => 1000}>
          {child}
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

function FromDialog({ closing }: { closing: boolean }) {
  const [dialog, setDialog] = useState(true)
  return (
    <>
      <Dialog open={dialog} title="Share">
        <button
          type="button"
          data-to-settings
          onClick={() => {
            if (closing) setDialog(false)
            openSettings()
          }}
        >
          All settings
        </button>
      </Dialog>
      <Opening />
    </>
  )
}

const settingsLayer = () => document.querySelector(".settings-over-dialog-layer")

describe("Settings over an open dialog", () => {
  it.each([
    { closing: false, layered: true },
    { closing: true, layered: false },
  ])(
    "takes the window over only from a dialog that stays (closing: $closing)",
    async ({ closing, layered }) => {
      await mount(1440, <FromDialog closing={closing} />)
      await act(async () =>
        document.querySelector<HTMLElement>("[data-to-settings]")?.click(),
      )
      expect(settings()).not.toBeNull()
      expect(settingsLayer() !== null).toBe(layered)
      expect(settings()?.contains(document.activeElement)).toBe(true)
      expect(settings()?.closest('[data-slot="dialog-body"]')).toBeNull()
    },
  )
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
          <ClockProvider now={() => 1000} elapsed={() => 1000}>
            <Provider store={testStore()}>
              {(() => {
                const Workspace = settingsCategoryPages.workspace
                return <Workspace />
              })()}
            </Provider>
          </ClockProvider>,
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

  it("opens on Mode: Simple, until Advanced mode lists the features to choose", async () => {
    localStorage.removeItem("nessa.desktop.app-mode")
    try {
      await mount()
      await act(async () => setOpen(true))
      await act(async () => navItem("Advanced")?.click())
      expect(tabNames()).toEqual([])
      const panel = () => document.querySelector("#settings-panel")
      const advancedSwitch = () =>
        panel()?.querySelector<HTMLButtonElement>(
          '[data-setting="advanced-mode"] [role="switch"]',
        )
      expect(panel()?.textContent).toContain("Advanced mode")
      expect(advancedSwitch()?.getAttribute("aria-checked")).toBe("false")
      expect(panel()?.querySelector("[data-feature]")).toBeNull()
      expect(navItem("Terminal")).toBeUndefined()
      await act(async () => advancedSwitch()?.click())
      const features = () =>
        [...(panel()?.querySelectorAll<HTMLElement>("[data-feature]") ?? [])].map(
          (each) => [
            each.dataset.feature,
            each.querySelector('[role="switch"]')?.getAttribute("aria-checked"),
          ],
        )
      expect(features()).toEqual([
        ["auto-approval-start", "false"],
        ["terminal-settings", "true"],
        ["ssh-hosts", "true"],
        ["teams", "true"],
        ["step-agents", "true"],
        ["services", "true"],
        ["keys", "true"],
        ["database", "true"],
        ["api", "true"],
        ["own-worktree", "true"],
        ["branch-names", "true"],
      ])
      expect(navItem("Terminal")).toBeDefined()
      const pick = panel()?.querySelector<HTMLButtonElement>(
        '[data-feature="auto-approval-start"] [role="switch"]',
      )
      expect(pick?.closest("[data-feature]")?.textContent).toContain(
        "Start chats in Auto approval",
      )
      await act(async () => pick?.click())
      expect(pick?.getAttribute("aria-checked")).toBe("true")
      expect(
        JSON.parse(localStorage.getItem("nessa.desktop.app-mode") ?? "null"),
      ).toEqual({
        mode: "advanced",
        picks: { "auto-approval-start": true },
      })
      await act(async () =>
        panel()
          ?.querySelector<HTMLButtonElement>(
            '[data-feature="terminal-settings"] [role="switch"]',
          )
          ?.click(),
      )
      expect(navItem("Terminal")).toBeUndefined()
      await act(async () => advancedSwitch()?.click())
      expect(panel()?.querySelector("[data-feature]")).toBeNull()
      expect(
        JSON.parse(localStorage.getItem("nessa.desktop.app-mode") ?? "null"),
      ).toEqual({
        mode: "simple",
        picks: { "auto-approval-start": true, "terminal-settings": false },
      })
    } finally {
      localStorage.removeItem("nessa.desktop.app-mode")
    }
  })

  it("shows Experimental stacked on the Advanced page, with the previews on offer", async () => {
    await mount()
    await act(async () => setOpen(true))
    await act(async () => navItem("Advanced")?.click())
    expect(document.querySelector("#settings-heading")?.textContent).toBe("Advanced")
    expect(document.querySelector(".settings-dek")).toBeNull()
    const panel = document.querySelector("#settings-panel")
    expect(panel?.textContent).toContain("Subagents")
    expect(panel?.textContent).toContain("Subagents")
    expect(panel?.textContent).not.toContain("Mock agents")
    expect(panel?.textContent).not.toContain("Side rail")
    const subagents = panel?.querySelector<HTMLButtonElement>(
      '[data-setting="subagents-preview"] [role="switch"]',
    )
    expect(subagents?.getAttribute("aria-checked")).toBe("true")
    await act(async () => subagents?.click())
    expect(subagents?.getAttribute("aria-checked")).toBe("false")
  })

  it("shows Mock agents only when LaunchSourcesProvider marks them available", async () => {
    await act(async () =>
      root.render(
        <Provider store={testStore()}>
          <ClockProvider now={() => 1000} elapsed={() => 1000}>
            <LaunchSourcesProvider gateway={undefined} available>
              <Harness />
            </LaunchSourcesProvider>
          </ClockProvider>
        </Provider>,
      ),
    )
    await act(async () => setOpen(true))
    await act(async () => navItem("Advanced")?.click())
    expect(document.querySelector('[data-section="mock-agents"]')).not.toBeNull()
  })
})

describe("Privacy and permissions", () => {
  it("stacks remembered rules and notifications on the Privacy and permissions page", async () => {
    vi.stubGlobal("Notification", { permission: "default", requestPermission: vi.fn() })
    await mount()
    await act(async () => setOpen(true))
    const privacy = [
      ...document.querySelectorAll<HTMLButtonElement>(".settings-nav-item"),
    ].find((item) => item.textContent?.trim() === "Privacy and permissions")
    expect(privacy).toBeDefined()
    await act(async () => privacy?.click())
    for (const id of ["remembered-rules", "review-notices"])
      expect(document.querySelector(`[data-setting="${id}"]`), id).not.toBeNull()
  })
})

describe("what Settings offers", () => {
  it("offers no control that would do nothing", async () => {
    await act(async () =>
      root.render(
        <ClockProvider now={() => 1000} elapsed={() => 1000}>
          <Provider store={testStore()}>
            {settingsCategories.map((category) => {
              const Page = settingsCategoryPages[category.id]
              return <Page key={category.id} />
            })}
          </Provider>
        </ClockProvider>,
      ),
    )
    const available = [
      ...host.querySelectorAll("[data-setting]:not([data-pending], [data-disabled])"),
    ]
    expect(
      available.every((row) => row.querySelectorAll("button:disabled").length === 0),
    ).toBe(true)
  })

  it("never titles a group as its page is named, so no word shows twice at once", async () => {
    for (const category of settingsCategories) {
      const Page = settingsCategoryPages[category.id]
      await act(async () =>
        root.render(
          <ClockProvider now={() => 1000} elapsed={() => 1000}>
            <Provider store={testStore()}>
              <Page />
            </Provider>
          </ClockProvider>,
        ),
      )
      const titles = [
        ...host.querySelectorAll('.settings-group:not([data-title="hidden"]) > h2'),
      ].map((title) => title.textContent?.trim())
      expect(titles, category.id).not.toContain(category.label)
    }
  })

  const sessionList = ["show-session-list", "running-first"] as const
  for (const [layout, applies] of [
    ["columns", true],
    ["sidebar", false],
  ] as const)
    it(`${applies ? "enables" : "disables, saying where they apply,"} the session list's settings in ${layout}`, async () => {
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
            <ClockProvider now={() => 1000} elapsed={() => 1000}>
              <Provider store={testStore()}>
                {(() => {
                  const Workspace = settingsCategoryPages.workspace
                  return <Workspace />
                })()}
              </Provider>
            </ClockProvider>,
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

  it("walks scope-grouped search results in displayed order with ArrowDown and ArrowUp", async () => {
    await mount()
    await act(async () => setOpen(true))
    const search = document.querySelector<HTMLInputElement>(
      'input[aria-label="Search settings"]',
    )
    expect(search).not.toBeNull()
    const setter = Object.getOwnPropertyDescriptor(
      HTMLInputElement.prototype,
      "value",
    )?.set
    await act(async () => {
      setter?.call(search, "agent")
      search?.dispatchEvent(new Event("input", { bubbles: true }))
    })
    const buttons = [
      ...document.querySelectorAll<HTMLButtonElement>("#settings-results button"),
    ]
    expect(buttons.length).toBeGreaterThanOrEqual(2)
    search?.focus()
    await act(async () => {
      search?.dispatchEvent(
        new KeyboardEvent("keydown", { key: "ArrowDown", bubbles: true }),
      )
    })
    expect(document.activeElement).toBe(buttons[0])
    await act(async () => {
      buttons[0]?.dispatchEvent(
        new KeyboardEvent("keydown", { key: "ArrowDown", bubbles: true }),
      )
    })
    expect(document.activeElement).toBe(buttons[1])
    await act(async () => {
      buttons[1]?.dispatchEvent(
        new KeyboardEvent("keydown", { key: "ArrowUp", bubbles: true }),
      )
    })
    expect(document.activeElement).toBe(buttons[0])
    await act(async () => {
      buttons[0]?.dispatchEvent(
        new KeyboardEvent("keydown", { key: "ArrowUp", bubbles: true }),
      )
    })
    expect(document.activeElement).toBe(search)
  })

  it("renders a data-section anchor for every tab of every multi-section category", async () => {
    await act(async () =>
      root.render(
        <Provider store={testStore()}>
          <ClockProvider now={() => 1000} elapsed={() => 1000}>
            <LaunchSourcesProvider gateway={undefined} available>
              <Harness />
            </LaunchSourcesProvider>
          </ClockProvider>
        </Provider>,
      ),
    )
    await act(async () => setOpen(true))
    for (const category of settingsCategories) {
      if (category.tabs.length <= 1) continue
      const button = [
        ...document.querySelectorAll<HTMLButtonElement>(
          ".settings-nav-item:not(.settings-result)",
        ),
      ].find((each) => each.textContent?.trim() === category.label)
      expect(button, category.id).toBeDefined()
      await act(async () => button?.click())
      for (const tab of category.tabs) {
        if ("gate" in tab && ["setup", "worktrees"].includes(tab.gate)) continue
        expect(
          document.querySelector(`[data-section="${tab.id}"]`),
          `${category.id}/${tab.id}`,
        ).not.toBeNull()
      }
    }
  })

  it("scrolls to the matching stacked section when a section search result is chosen", async () => {
    await mount()
    await act(async () => setOpen(true))
    const scrolled: string[] = []
    const originalScrollIntoView = Element.prototype.scrollIntoView
    Element.prototype.scrollIntoView = function scrollIntoView() {
      const section = this.getAttribute("data-section")
      if (section) scrolled.push(section)
    }
    try {
      const search = document.querySelector<HTMLInputElement>(
        'input[aria-label="Search settings"]',
      )
      const setter = Object.getOwnPropertyDescriptor(
        HTMLInputElement.prototype,
        "value",
      )?.set
      for (const [query, expectedSection] of [
        ["motion", "motion"],
        ["keyboard", "keyboard"],
      ] as const) {
        await act(async () => {
          setter?.call(search, query)
          search?.dispatchEvent(new Event("input", { bubbles: true }))
        })
        const result = [
          ...document.querySelectorAll<HTMLButtonElement>("#settings-results button"),
        ].find((each) => each.textContent?.toLowerCase().includes(query))
        expect(result, query).toBeDefined()
        await act(async () => result?.click())
        expect(scrolled.at(-1), query).toBe(expectedSection)
      }
    } finally {
      Element.prototype.scrollIntoView = originalScrollIntoView
    }
  })
})

describe("Plugins", () => {
  const installed: InstalledAppsContextValue = {
    gateway: {
      catalogue: async () => [],
      permissions: async () => ({ requested: [], turnedOff: [] }),
    } as Partial<InstalledAppsGateway> as InstalledAppsGateway,
    outsideKeys: undefined,
    sandbox: undefined,
    appSessions: undefined,
    pickedCommands: pickedCommands(),
    installable: true,
    requestId: () => "r",
    listing: {
      kind: "ready",
      apps: [
        {
          pluginId: "student-workspace",
          packageVersion: "1.3.0",
          digest: "a".repeat(64),
          setup: { step: "live", trust: "local" },
          views: [],
          commands: [],
        } as InstalledPlugin,
      ],
    },
    mountedApps: [],
    refresh: () => {},
    setMounted: async () => undefined,
    setUp: async () => false,
    update: async () => false,
    showSheetIn: () => {},
    changes: unownedAppChanges,
  }
  const navItem = (label: string) =>
    [...document.querySelectorAll<HTMLButtonElement>(".settings-nav-item")].find(
      (item) => item.textContent?.trim() === label,
    )
  const titles = () => [
    document.querySelector(".settings-masthead .settings-title")?.textContent ?? null,
    document.querySelector(".settings-bar-title")?.textContent,
  ]
  const openCard = () =>
    act(async () =>
      document
        .querySelector<HTMLButtonElement>(
          '[data-plugin="app:student-workspace"] [data-slot="plugin-tile"]',
        )
        ?.click(),
    )
  const page = () => document.querySelector("[data-plugin-page]")
  const plugins = "Plugins"

  it("[PLUGIN-017|test|chosen-again-lists] gives the page title back when a plugin page is left by the sidebar or search", async () => {
    await act(async () =>
      root.render(
        <Provider store={testStore()}>
          <ClockProvider now={() => 1000} elapsed={() => 1000}>
            <InstalledAppsContext.Provider value={installed}>
              <Harness />
            </InstalledAppsContext.Provider>
          </ClockProvider>
        </Provider>,
      ),
    )
    await act(async () => setOpen(true))
    await act(async () => navItem("Plugins")?.click())
    expect(titles()).toEqual([plugins, plugins])
    await openCard()
    expect(page()).not.toBeNull()
    expect(titles()).toEqual([null, ""])
    await act(async () => navItem("Plugins")?.click())
    expect(page()).toBeNull()
    expect(titles()).toEqual([plugins, plugins])
    await openCard()
    await act(async () => navItem("Appearance")?.click())
    expect(titles()).toEqual(["Appearance", "Appearance"])
    await act(async () => navItem("Plugins")?.click())
    expect(page()).toBeNull()
    await openCard()
    const search = document.querySelector<HTMLInputElement>(
      'input[aria-label="Search settings"]',
    )
    await act(async () => {
      Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")?.set?.call(
        search,
        "plugins",
      )
      search?.dispatchEvent(new Event("input", { bubbles: true }))
    })
    const result = [
      ...document.querySelectorAll<HTMLButtonElement>("#settings-results button"),
    ].find((each) => each.textContent?.includes("Plugins"))
    await act(async () => result?.click())
    expect(page()).toBeNull()
    expect(titles()).toEqual([plugins, plugins])
  })
})

describe("the app setup sheet", () => {
  const pageApp: CheckedAppPackage = {
    package: { manifest: "bm90ZXM=", assets: [] },
    review: {
      pluginId: "notes",
      packageVersion: "1.0.0",
      entrypoint: "index.html",
      assetCount: 1,
      digest: "c".repeat(64),
      requestedCapabilities: [],
      desktop: [],
      views: [wholeAppView],
      trust: "local",
      tools: [],
    },
  }
  let context: InstalledAppsContextValue | undefined
  function Take() {
    context = useContext(InstalledAppsContext)
    return null
  }
  const sheet = () => document.querySelector("[data-setup-sheet]")
  const inSettings = () => sheet()?.closest("[data-settings-layers]") != null
  const settled = () =>
    act(async () => {
      await new Promise((resolve) => setTimeout(resolve, 0))
    })
  const drawn = async (gateway: InstalledAppsGateway) => {
    await act(async () =>
      root.render(
        <Provider store={testStore()}>
          <ClockProvider now={() => 1000} elapsed={() => 1000}>
            <InstalledAppsProvider gateway={gateway} installable>
              <Take />
              <Harness />
            </InstalledAppsProvider>
          </ClockProvider>
        </Provider>,
      ),
    )
  }
  const asking = async (work: "setUp" | "update", gateway: InstalledAppsGateway) => {
    let asked: Promise<boolean> | undefined
    await act(async () => {
      asked =
        work === "setUp"
          ? context?.setUp(gateway, pageApp.package, pageApp.review)
          : context?.update(gateway, pageApp.package)
    })
    await vi.waitFor(async () => {
      await settled()
      expect(sheet()).not.toBeNull()
    })
    return { asked }
  }

  for (const work of ["setUp", "update"] as const)
    it(`[PLUGIN-004|test|sheet-every-step] is drawn over Settings, and stays answerable as Settings opens and closes (${work})`, async () => {
      const gateway = {
        installed: async () => [],
        update: vi.fn(async () => ({
          kind: "asked",
          review: pageApp.review,
          turnedOff: [],
          added: [],
        })),
      } as Partial<InstalledAppsGateway> as InstalledAppsGateway
      await drawn(gateway)
      const { asked } = await asking(work, gateway)
      expect(inSettings()).toBe(false)
      await act(async () => setOpen(true))
      await settled()
      expect(settings()).not.toBeNull()
      expect(inSettings()).toBe(true)
      await act(async () => setOpen(false))
      await settled()
      expect(settings()).toBeNull()
      expect(sheet()?.isConnected).toBe(true)
      await act(async () =>
        document.querySelector<HTMLButtonElement>("[data-setup-cancel]")?.click(),
      )
      await expect(asked).resolves.toBe(false)
      expect(sheet()).toBeNull()
    })

  it("[PLUGIN-004|test|sheet-every-step] answers a setup asked for as the window goes", async () => {
    const gateway = {
      installed: async () => [],
    } as Partial<InstalledAppsGateway> as InstalledAppsGateway
    await drawn(gateway)
    let answered: boolean | undefined
    await act(async () => {
      void context
        ?.setUp(gateway, pageApp.package, pageApp.review)
        .then((answer) => (answered = answer))
      root.unmount()
    })
    await settled()
    expect(answered).toBe(false)
  })

  it("[PLUGIN-005|test|local-update-asks-again] answers an update that asks after the window went", async () => {
    let answer: ((checked: unknown) => void) | undefined
    const update = vi.fn(() => new Promise((resolve) => (answer = resolve)))
    const gateway = {
      installed: async () => [],
      update,
    } as Partial<InstalledAppsGateway> as InstalledAppsGateway
    await drawn(gateway)
    let answered: boolean | undefined
    await act(async () => {
      void context
        ?.update(gateway, pageApp.package)
        .then((updated) => (answered = updated))
    })
    expect(update).toHaveBeenCalledOnce()
    await act(async () => root.unmount())
    answer?.({ kind: "asked", review: pageApp.review, turnedOff: [], added: [] })
    await vi.waitFor(() => expect(answered).toBe(false))
    expect(update).toHaveBeenCalledOnce()
  })

  it("[PLUGIN-004|test|sheet-every-step] gives focus back to what opened it after it moved to Settings and back", async () => {
    const gateway = {
      installed: async () => [],
    } as Partial<InstalledAppsGateway> as InstalledAppsGateway
    await drawn(gateway)
    const button = document.createElement("button")
    document.body.append(button)
    button.focus()
    const replaced = await asking("setUp", gateway)
    const { asked } = await asking("setUp", gateway)
    await expect(replaced.asked).resolves.toBe(false)
    await act(async () => setOpen(true))
    await settled()
    await act(async () => setOpen(false))
    await settled()
    expect(sheet()?.contains(document.activeElement)).toBe(true)
    await act(async () =>
      document.querySelector<HTMLButtonElement>("[data-setup-cancel]")?.click(),
    )
    await expect(asked).resolves.toBe(false)
    await vi.waitFor(async () => {
      await settled()
      expect(document.activeElement).toBe(button)
    })
    button.remove()
  })
})

describe("opening Settings on a tab", () => {
  const shown = () =>
    document.querySelector('.settings-nav-item[aria-current="page"]')?.textContent?.trim()

  it.each([
    { asked: "layout", category: "Workspace" },
    { asked: "no-such-tab", category: "Appearance" },
    { asked: { type: "click" }, category: "Appearance" },
    { asked: undefined, category: "Appearance" },
  ])("asked for $asked, shows $category", async ({ asked, category }) => {
    await mount(1440, <Opening />)
    await act(async () => openSettings(asked as Parameters<typeof openSettings>[0]))
    expect(shown()).toBe(category)
  })
})

describe("[VOICECALL-005|test|settings-about] Settings opened about something", () => {
  const search = () => document.querySelector<HTMLInputElement>(".settings-search input")
  const page = () => document.querySelector(".settings-title")?.textContent

  it("shows the first match of its own search, again when already open, and closes for the workspace", async () => {
    await mount(1440, <Opening />)
    const about = async (words: string) => {
      let answer: Promise<boolean> | undefined
      await act(async () => void (answer = openSettingsAbout(words)))
      return answer
    }
    expect(await about("theme")).toBe(true)
    expect(page()).toBe("Appearance")
    expect(search()?.value).toBe("theme")
    expect(await about("browser")).toBe(true)
    expect(page()).toBe("Browser")
    expect(searchSettings("replay onboarding")).not.toEqual([])
    expect(await about("replay onboarding"), "hidden in this host").toBe(false)
    expect(await about("no such thing")).toBe(false)
    expect(document.querySelector(".settings-nav-empty")?.textContent).toContain(
      "No results",
    )
    await act(async () => desktopEventBus.emit("show-workspace"))
    expect(settings()).toBeNull()
  })
  it("answers a question the window never got to show", async () => {
    await mount(1440, <Opening />)
    let first: Promise<boolean> | undefined
    await act(async () => {
      first = openSettingsAbout("theme")
      openSettings()
    })
    expect(await first).toBe(false)
    let second: Promise<boolean> | undefined
    await act(async () => {
      second = openSettingsAbout("theme")
      desktopEventBus.emit("show-workspace")
    })
    expect(await second).toBe(false)
  })
})
