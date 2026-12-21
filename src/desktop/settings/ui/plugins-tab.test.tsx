// @vitest-environment jsdom
import { act, useLayoutEffect, useState } from "react"
import { renderToStaticMarkup } from "react-dom/server"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, expect, it, vi } from "vitest"
import type { InstalledApp } from "@nessa/client"
import {
  InstalledAppsContext,
  type InstalledAppsContextValue,
} from "../../installed-apps/ui/installed-apps-context"
import type { InstalledAppsGateway } from "../../installed-apps/adapters/installed-apps-gateway"
import type { McpServersGateway } from "../adapters/mcp-servers-gateway"
import type { NativeHooksGateway } from "../adapters/native-hooks-gateway"
import { sentences } from "../model/mcp-servers"
import type { SettingsTabId } from "../model/settings-catalogue"
import { CookieHelpersContext, type CookieHelpersSource } from "./browser-settings"
import { PluginsTab } from "./plugins-tab"
import {
  SettingsOpenTab,
  SettingsOwnHeader,
  SettingsPageChosen,
} from "./settings-controls"
import { McpServersProvider, NativeHooksProvider } from "./settings-wiring"

let root: Root
let host: HTMLDivElement

beforeEach(() => {
  ;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true
  host = document.createElement("div")
  document.body.append(host)
  root = createRoot(host)
})

afterEach(async () => {
  await act(async () => root.unmount())
  host.remove()
})

const student = {
  appId: "student-workspace",
  packageVersion: "1.3.0",
  digest: "a".repeat(64),
  setup: { step: "live", trust: "local" },
} as InstalledApp

const butler = {
  appId: "repo-butler",
  packageVersion: "0.1.0",
  digest: "b".repeat(64),
  source: "butler.example.com",
  setup: { step: "row", trust: "local" },
} as InstalledApp

const pending = () => new Promise<never>(() => {})

function servers(list: McpServersGateway["list"]): McpServersGateway {
  return {
    limits: { inspectDeadlineMs: 1000 },
    follow: (handler) => {
      handler({ type: "connected" })
      return () => {}
    },
    list,
    save: pending,
    remove: pending,
    inspect: pending,
    authorize: pending,
    revoke: pending,
  }
}

const listed = servers(async () => ({
  ok: true,
  value: {
    revision: "1",
    servers: [
      {
        name: "github",
        command: "npx",
        args: ["server-github"],
        envNames: [],
        enabled: true,
        managed: false,
      },
    ],
  },
}))

const hookGateway: NativeHooksGateway = {
  read: async () => ({ ok: true, choice: { claude: true, codex: false } }),
  set: pending,
}

function apps(list: readonly InstalledApp[]): InstalledAppsContextValue {
  return {
    gateway: {} as InstalledAppsGateway,
    outsideKeys: undefined,
    sandbox: undefined,
    appSessions: undefined,
    installable: true,
    requestId: () => "r",
    listing: { kind: "ready", apps: list },
    mountedApps: [],
    refresh: () => {},
    markChanged: () => {},
    setMounted: async () => undefined,
    setUp: async () => false,
    update: async () => false,
  }
}

let setApps: (list: readonly InstalledApp[]) => void = () => {}

const owned: boolean[] = []
const painted: string[][] = []

function Probe() {
  useLayoutEffect(() => {
    painted.push(
      [...host.querySelectorAll("[data-plugin]")].map(
        (card) => card.getAttribute("data-plugin") ?? "",
      ),
    )
  })
  return null
}

function Harness({
  mcp,
  opened,
  hooks = hookGateway,
  helpers,
  chosen = 0,
}: {
  mcp: McpServersGateway | undefined
  opened: SettingsTabId[]
  hooks?: NativeHooksGateway
  helpers?: CookieHelpersSource
  chosen?: number
}) {
  const [list, setList] = useState<readonly InstalledApp[]>([student, butler])
  setApps = setList
  return (
    <InstalledAppsContext.Provider value={apps(list)}>
      <McpServersProvider gateway={mcp}>
        <NativeHooksProvider gateway={hooks}>
          <CookieHelpersContext.Provider value={helpers}>
            <SettingsOpenTab.Provider value={(tab) => opened.push(tab)}>
              <SettingsOwnHeader.Provider value={(own) => owned.push(own)}>
                <SettingsPageChosen.Provider value={chosen}>
                  <PluginsTab />
                  <Probe />
                </SettingsPageChosen.Provider>
              </SettingsOwnHeader.Provider>
            </SettingsOpenTab.Provider>
          </CookieHelpersContext.Provider>
        </NativeHooksProvider>
      </McpServersProvider>
    </InstalledAppsContext.Provider>
  )
}

const cards = () =>
  [...host.querySelectorAll("[data-plugin]")].map((card) => [
    card.getAttribute("data-plugin"),
    card.querySelector(".settings-plugin-line")?.textContent,
  ])

const back = () =>
  host
    .querySelector<HTMLButtonElement>('[data-plugin-page] [data-slot="breadcrumb-link"]')
    ?.click()

const openButton = (id: string) =>
  host.querySelector<HTMLButtonElement>(`[data-plugin="${id}"] .settings-plugin-open`)

const open = async (id: string) =>
  act(async () =>
    host
      .querySelector<HTMLButtonElement>(`[data-plugin="${id}"] .settings-plugin-open`)
      ?.click(),
  )

it("[PLUGIN-017|test|lists-every-owner] lists each installed app, server and agent's hooks through its owner", async () => {
  await act(async () => root.render(<Harness mcp={listed} opened={[]} />))
  expect(cards()).toEqual([
    ["hooks:claude", "Hooks · On"],
    ["hooks:codex", "Hooks · Off"],
    ["mcpServer:name:github", `MCP server · ${sentences.local}`],
    ["app:repo-butler", "App · Setup didn’t finish"],
    ["app:student-workspace", "App · Ready"],
  ])
  expect(host.querySelector("[data-plugins-unread]")).toBeNull()
  expect(host.querySelector("[data-plugins-reading]")).toBeNull()
})

it("[PLUGIN-017|test|unread-source-said] says which source it could not read, and which it is still reading", async () => {
  await act(async () =>
    root.render(
      <Harness
        mcp={servers(async () => ({ ok: false, failure: { kind: "unanswered" } }))}
        opened={[]}
      />,
    ),
  )
  expect(host.querySelector("[data-plugins-unread]")?.textContent).toBe(
    sentences.listFailed,
  )
  expect(cards().map(([id]) => id)).not.toContain("mcpServer:name:github")
  await act(async () => root.render(<Harness mcp={servers(pending)} opened={[]} />))
  expect(host.querySelector("[data-plugins-reading]")?.textContent).toBe(
    "Reading MCP servers…",
  )
})

it("[PLUGIN-017|test|search-narrows] narrows the cards as the person types", async () => {
  await act(async () => root.render(<Harness mcp={listed} opened={[]} />))
  const field = host.querySelector<HTMLInputElement>('input[aria-label="Search plugins"]')
  const setValue = Object.getOwnPropertyDescriptor(
    HTMLInputElement.prototype,
    "value",
  )?.set
  await act(async () => {
    setValue?.call(field, "student")
    field?.dispatchEvent(new Event("input", { bubbles: true }))
  })
  expect(cards().map(([id]) => id)).toEqual(["app:student-workspace"])
  await act(async () => {
    setValue?.call(field, "zzz")
    field?.dispatchEvent(new Event("input", { bubbles: true }))
  })
  expect(host.querySelector("[data-plugins-empty]")?.textContent).toBe(
    "No plugins match “zzz”.",
  )
})

it("[PLUGIN-017|test|opens-its-owner] opens a card's page, and its one action opens the page that owns it", async () => {
  const opened: SettingsTabId[] = []
  await act(async () => root.render(<Harness mcp={listed} opened={opened} />))
  await open("app:repo-butler")
  const page = host.querySelector("[data-plugin-page]")
  expect(page?.getAttribute("data-plugin-page")).toBe("app:repo-butler")
  expect(page?.querySelector("#settings-heading")?.textContent).toBe("Repo butler")
  expect(page?.textContent).toContain("By butler.example.com")
  expect(page?.querySelector(".settings-plugin-parts-heading")?.textContent).toBe("Apps1")
  expect(page?.textContent).toContain("Version 0.1.0")
  const owner = page?.querySelector<HTMLButtonElement>("[data-plugin-owner]")
  expect(owner?.getAttribute("aria-label")).toBe("Open Workspace › Apps")
  await act(async () => owner?.click())
  expect(opened).toEqual(["installed-apps"])
  await act(async () => back())
  expect(host.querySelector("[data-plugin-page]")).toBeNull()
})

it("[PLUGIN-017|test|page-follows-the-listing] goes back to the list when the open card's app is uninstalled, and stays there when it is installed again", async () => {
  await act(async () => root.render(<Harness mcp={listed} opened={[]} />))
  await open("app:student-workspace")
  expect(host.querySelector("[data-plugin-page]")).not.toBeNull()
  await act(async () => setApps([butler]))
  expect(host.querySelector("[data-plugin-page]")).toBeNull()
  expect(cards().map(([id]) => id)).not.toContain("app:student-workspace")
  await act(async () => setApps([student, butler]))
  expect(host.querySelector("[data-plugin-page]")).toBeNull()
  expect(cards().map(([id]) => id)).toContain("app:student-workspace")
})

it("[PLUGIN-017|test|unread-source-said] keeps the answer of the gateway it shows when a replaced one answers late", async () => {
  let answerLate: (
    value: Awaited<ReturnType<McpServersGateway["list"]>>,
  ) => void = () => {}
  const late = servers(
    () =>
      new Promise((resolve) => {
        answerLate = resolve
      }),
  )
  await act(async () => root.render(<Harness mcp={late} opened={[]} />))
  await act(async () => root.render(<Harness mcp={listed} opened={[]} />))
  await act(async () => answerLate({ ok: false, failure: { kind: "unanswered" } }))
  expect(host.querySelector("[data-plugins-unread]")).toBeNull()
  expect(cards().map(([id]) => id)).toContain("mcpServer:name:github")
})

const helperSource = (
  answer: Awaited<ReturnType<CookieHelpersSource["read"]>>,
): CookieHelpersSource => ({ read: async () => answer })

const twoHelpers = helperSource({
  kind: "helpers",
  helpers: [
    { hosts: ["github.com"], state: "ready" },
    { hosts: ["github.com"], state: "missing" },
  ],
})

it("[PLUGIN-017|test|unread-source-said] lists nothing and says nothing for a gateway not managing MCP servers", async () => {
  await act(async () =>
    root.render(
      <Harness
        mcp={servers(async () => ({ ok: false, failure: { kind: "notConfigured" } }))}
        opened={[]}
      />,
    ),
  )
  expect(cards().map(([id]) => id)).toEqual([
    "hooks:claude",
    "hooks:codex",
    "app:repo-butler",
    "app:student-workspace",
  ])
  expect(host.querySelector("[data-plugins-unread]")).toBeNull()
  expect(host.querySelector("[data-plugins-reading]")).toBeNull()
})

it("[PLUGIN-017|test|unread-source-said] says the MCP servers tab's own sentence for a list it refused", async () => {
  await act(async () =>
    root.render(
      <Harness
        mcp={servers(async () => ({ ok: false, failure: { kind: "forbidden" } }))}
        opened={[]}
      />,
    ),
  )
  expect(
    [...host.querySelectorAll("[data-plugins-unread]")].map((note) => note.textContent),
  ).toEqual([sentences.notAdmin])
})

const noHooks: NativeHooksGateway = {
  read: async () => ({
    ok: true,
    choice: { claude: true, codex: false },
    unconfigured: ["claude", "codex"],
  }),
  set: pending,
}

it("[PLUGIN-017|test|unread-source-said] says nothing is installed only once every source is read", async () => {
  await act(async () =>
    root.render(<Harness mcp={servers(pending)} opened={[]} hooks={noHooks} />),
  )
  await act(async () => setApps([]))
  expect(cards()).toEqual([])
  expect(host.querySelector("[data-plugins-empty]")).toBeNull()
  expect(host.querySelector("[data-plugins-reading]")?.textContent).toBe(
    "Reading MCP servers…",
  )
  await act(async () =>
    root.render(
      <Harness
        mcp={servers(async () => ({ ok: true, value: { revision: "1", servers: [] } }))}
        opened={[]}
        hooks={noHooks}
        helpers={helperSource({ kind: "helpers", helpers: [] })}
      />,
    ),
  )
  expect(host.querySelector("[data-plugins-empty]")?.textContent).toBe(
    "Nothing installed yet.",
  )
})

it("[PLUGIN-017|test|unread-source-said] starts as reading each source this window has, before any answer", () => {
  const markup = renderToStaticMarkup(
    <Harness mcp={listed} opened={[]} helpers={twoHelpers} />,
  )
  expect(markup).toContain("Reading MCP servers, Hooks and Cookie helpers…")
  expect(markup).not.toContain("Nothing installed yet.")
})

it("[PLUGIN-017|test|unread-source-said] never paints a replaced source's cards", async () => {
  const otherHooks: NativeHooksGateway = { read: pending, set: pending }
  const otherHelpers: CookieHelpersSource = { read: pending }
  await act(async () =>
    root.render(<Harness mcp={listed} opened={[]} helpers={twoHelpers} />),
  )
  expect(cards().map(([id]) => id)).toEqual(
    expect.arrayContaining([
      "mcpServer:name:github",
      "hooks:claude",
      "cookieHelper:0",
      "cookieHelper:1",
    ]),
  )
  painted.length = 0
  await act(async () =>
    root.render(
      <Harness
        mcp={servers(pending)}
        opened={[]}
        hooks={otherHooks}
        helpers={otherHelpers}
      />,
    ),
  )
  expect(painted.length).toBeGreaterThan(0)
  for (const ids of painted)
    expect(ids).toEqual(["app:repo-butler", "app:student-workspace"])
  expect(host.querySelector("[data-plugins-reading]")?.textContent).toBe(
    "Reading MCP servers, Hooks and Cookie helpers…",
  )
})

function held<T>() {
  let answer: (value: T) => void = () => {}
  const promise = () =>
    new Promise<T>((resolve) => {
      answer = resolve
    })
  return { promise, answer: (value: T) => answer(value) }
}

it("[PLUGIN-017|test|unread-source-said] keeps the hooks and helpers of the sources it shows when replaced ones answer late", async () => {
  const lateHooks = held<Awaited<ReturnType<NativeHooksGateway["read"]>>>()
  const lateHelpers = held<Awaited<ReturnType<CookieHelpersSource["read"]>>>()
  await act(async () =>
    root.render(
      <Harness
        mcp={listed}
        opened={[]}
        hooks={{ read: lateHooks.promise, set: pending }}
        helpers={{ read: lateHelpers.promise }}
      />,
    ),
  )
  await act(async () =>
    root.render(<Harness mcp={listed} opened={[]} helpers={twoHelpers} />),
  )
  await act(async () => {
    lateHooks.answer({ ok: false })
    lateHelpers.answer({ kind: "helpers", helpers: [] })
  })
  expect(host.querySelector("[data-plugins-unread]")).toBeNull()
  expect(cards()).toEqual(
    expect.arrayContaining([
      ["hooks:claude", "Hooks · On"],
      ["cookieHelper:0", "Cookie helper · Ready"],
    ]),
  )
})

it("[PLUGIN-017|test|unread-source-said] drops a hooks or helpers answer that arrives after the page left", async () => {
  const lateHooks = held<Awaited<ReturnType<NativeHooksGateway["read"]>>>()
  const lateHelpers = held<Awaited<ReturnType<CookieHelpersSource["read"]>>>()
  const errors = vi.spyOn(console, "error").mockImplementation(() => {})
  await act(async () =>
    root.render(
      <Harness
        mcp={listed}
        opened={[]}
        hooks={{ read: lateHooks.promise, set: pending }}
        helpers={{ read: lateHelpers.promise }}
      />,
    ),
  )
  await act(async () => root.render(<></>))
  await act(async () => {
    lateHooks.answer({ ok: true, choice: { claude: true, codex: true } })
    lateHelpers.answer({
      kind: "helpers",
      helpers: [{ hosts: ["github.com"], state: "ready" }],
    })
  })
  expect(errors).not.toHaveBeenCalled()
  expect(host.querySelector("[data-plugin]")).toBeNull()
  errors.mockRestore()
})

it("[PLUGIN-017|test|lists-every-owner] gives two cookie helpers for the same hosts a card each", async () => {
  await act(async () =>
    root.render(<Harness mcp={listed} opened={[]} helpers={twoHelpers} />),
  )
  expect(cards().filter(([id]) => id?.startsWith("cookieHelper:"))).toEqual([
    ["cookieHelper:0", "Cookie helper · Ready"],
    ["cookieHelper:1", "Cookie helper · Helper not found"],
  ])
})

it("[PLUGIN-017|test|opens-its-owner] a card's page owns the Settings header and draws each part on a tile", async () => {
  owned.length = 0
  await act(async () => root.render(<Harness mcp={listed} opened={[]} />))
  await open("mcpServer:name:github")
  expect(owned).toEqual([true])
  const page = host.querySelector("[data-plugin-page]")
  expect(page?.querySelector("h2")?.id).toBe("settings-heading")
  expect(page?.querySelectorAll(".settings-plugin-part .mark-tile")).toHaveLength(1)
  await act(async () => back())
  expect(owned).toEqual([true, false])
})

it("[PLUGIN-017|test|focus-follows-the-page] focuses an opened page's heading, and the card it came from on Back", async () => {
  await act(async () => root.render(<Harness mcp={listed} opened={[]} />))
  openButton("app:repo-butler")?.focus()
  await open("app:repo-butler")
  const heading = host.querySelector<HTMLElement>("[data-plugin-page] #settings-heading")
  expect(heading?.tabIndex).toBe(-1)
  expect(document.activeElement).toBe(heading)
  expect(
    host.querySelector(
      '[data-plugin-page] nav[data-slot="breadcrumb"] [aria-current="page"]',
    )?.textContent,
  ).toBe("Repo butler")
  await act(async () => back())
  expect(host.querySelector("[data-plugin-page]")).toBeNull()
  expect(document.activeElement).toBe(openButton("app:repo-butler"))
})

it("[PLUGIN-017|test|chosen-again-lists] goes back to the list when Plugins is chosen again, without moving focus", async () => {
  await act(async () => root.render(<Harness mcp={listed} opened={[]} chosen={1} />))
  await open("hooks:claude")
  expect(host.querySelector("[data-plugin-page]")).not.toBeNull()
  const elsewhere = document.createElement("button")
  document.body.append(elsewhere)
  elsewhere.focus()
  await act(async () => root.render(<Harness mcp={listed} opened={[]} chosen={2} />))
  expect(host.querySelector("[data-plugin-page]")).toBeNull()
  expect(cards().map(([id]) => id)).toContain("hooks:claude")
  expect(owned.at(-1)).toBe(false)
  expect(document.activeElement).toBe(elsewhere)
  elsewhere.remove()
})
