// @vitest-environment jsdom
import { pickedCommands } from "../../installed-apps/adapters/picked-commands"
import { act, useContext, useLayoutEffect, useState } from "react"
import { renderToStaticMarkup } from "react-dom/server"
import { createRoot, type Root } from "react-dom/client"
import { ActiveWorkspaceProvider } from "../../workspace"
import { environmentsFixture } from "../fixture/environments-fixture"
import { afterEach, beforeEach, expect, it, vi, type Mock } from "vitest"
import {
  NessaRpcError,
  type PluginCatalogueEntry,
  type PluginsIssueCredentialResult,
  type CheckedAppPackage,
  type InstalledPlugin,
} from "@nessa/client/internal"
import {
  InstalledAppsContext,
  InstalledAppsProvider,
  type ChooseAppFolder,
  type InstalledAppsContextValue,
} from "../../installed-apps/ui/installed-apps-context"
import { unownedAppChanges } from "../../installed-apps/ui/use-app-changes-owner"
import type { InstalledAppsGateway } from "../../installed-apps/adapters/installed-apps-gateway"
import type { McpServersGateway } from "../adapters/mcp-servers-gateway"
import type { NativeHooksGateway } from "../adapters/native-hooks-gateway"
import { sentences } from "../model/mcp-servers"
import type { SettingsTabId } from "../model/settings-catalogue"
import type { CookieHelpersSource } from "../adapters/cookie-helpers-source"
import { PluginsTab } from "./plugins-tab"
import {
  SettingsOpenTab,
  SettingsOwnHeader,
  SettingsPageChosen,
  SettingsHeaderPlace,
} from "./settings-controls"
import { McpServersProvider, NativeHooksProvider } from "./settings-wiring"
import { wholeAppView } from "../../installed-apps/model/app-views"

const hostWindow = vi.hoisted(() => ({
  acceptAppSetup: vi.fn(async (..._args: unknown[]) => undefined),
  removeInstalledApp: vi.fn(async (_appId: string) => undefined),
  stopInstalledApp: vi.fn(async (_appId: string) => undefined),
  placeInstalledApp: vi.fn(async (..._args: unknown[]) => undefined),
  openInstalledApp: vi.fn(async (..._args: unknown[]) => undefined),
  handInstalledAppCredential: vi.fn(async (..._args: unknown[]) => undefined),
  runningInstalledApps: vi.fn(async () => [] as string[]),
  installedAppGrants: vi.fn(async (_appId: string) => ({
    requested: [] as string[],
    granted: [] as string[],
  })),
}))
vi.mock("../../../host", async (original) => ({
  ...(await original<typeof import("../../../host")>()),
  ...hostWindow,
}))

let root: Root
let host: HTMLDivElement
let header: HTMLElement | null

beforeEach(() => {
  ;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true
  host = document.createElement("div")
  document.body.append(host)
  header = document.createElement("div")
  const page = document.createElement("div")
  host.append(header, page)
  root = createRoot(page)
  for (const mocked of Object.values(hostWindow)) mocked.mockClear()
})

afterEach(async () => {
  await act(async () => root.unmount())
  host.remove()
})

const student = {
  pluginId: "student-workspace",
  packageVersion: "1.3.0",
  digest: "a".repeat(64),
  setup: { step: "live", trust: "local" },
  views: [],
  commands: [],
} as InstalledPlugin

const butler = {
  pluginId: "repo-butler",
  packageVersion: "0.1.0",
  digest: "b".repeat(64),
  source: "butler.example.com",
  setup: { step: "row", trust: "local" },
  views: [],
  commands: [],
} as InstalledPlugin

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

const asksNothing = async () => ({ requested: [], turnedOff: [] })

const emptyCatalogue = {
  catalogue: async () => [],
  permissions: asksNothing,
} as Partial<InstalledAppsGateway> as InstalledAppsGateway

function apps(list: readonly InstalledPlugin[]): InstalledAppsContextValue {
  return {
    gateway: emptyCatalogue,
    outsideKeys: undefined,
    sandbox: undefined,
    appSessions: undefined,
    pickedCommands: pickedCommands(),
    installable: true,
    requestId: () => "r",
    listing: { kind: "ready", apps: list },
    mountedApps: [],
    refresh: () => {},
    setMounted: async () => undefined,
    setUp: async () => false,
    update: async () => false,
    showSheetIn: () => {},
    changes: unownedAppChanges,
  }
}

let setApps: (list: readonly InstalledPlugin[]) => void = () => {}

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
  const [list, setList] = useState<readonly InstalledPlugin[]>([student, butler])
  setApps = setList
  return (
    <InstalledAppsContext.Provider value={apps(list)}>
      <McpServersProvider gateway={mcp}>
        <NativeHooksProvider gateway={hooks} cookieHelpers={helpers}>
          <SettingsOpenTab.Provider value={(tab) => opened.push(tab)}>
            <SettingsOwnHeader.Provider value={(own) => owned.push(own)}>
              <SettingsPageChosen.Provider value={chosen}>
                <SettingsHeaderPlace.Provider value={header}>
                  <PluginsTab />
                </SettingsHeaderPlace.Provider>
                <Probe />
              </SettingsPageChosen.Provider>
            </SettingsOwnHeader.Provider>
          </SettingsOpenTab.Provider>
        </NativeHooksProvider>
      </McpServersProvider>
    </InstalledAppsContext.Provider>
  )
}

const cards = () =>
  [...host.querySelectorAll("[data-plugin]")].map((card) => [
    card.getAttribute("data-plugin"),
    card.querySelector('[data-slot="plugin-tile-description"]')?.textContent,
  ])

const back = () =>
  host
    .querySelector<HTMLButtonElement>('[data-plugin-page] [data-slot="breadcrumb-link"]')
    ?.click()

const openButton = (id: string) =>
  host.querySelector<HTMLButtonElement>(`[data-plugin="${id}"] [data-slot="plugin-tile"]`)

const open = async (id: string) =>
  act(async () =>
    host
      .querySelector<HTMLButtonElement>(`[data-plugin="${id}"] [data-slot="plugin-tile"]`)
      ?.click(),
  )

it("[PLUGIN-017|test|lists-every-owner] lists each installed app, server and agent's hooks through its owner", async () => {
  await act(async () => root.render(<Harness mcp={listed} opened={[]} />))
  expect(cards()).toEqual([
    ["hooks:claude", "Hooks"],
    ["hooks:codex", "Hooks · Off"],
    ["mcpServer:name:github", "MCP server"],
    ["app:repo-butler", "App · Setup didn’t finish"],
    ["app:student-workspace", "App"],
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
  await open("mcpServer:name:github")
  const page = host.querySelector("[data-plugin-page]")
  expect(page?.getAttribute("data-plugin-page")).toBe("mcpServer:name:github")
  expect(page?.querySelector("#settings-heading")?.textContent).toBe("github")
  expect(page?.textContent).toContain("On this gateway")
  expect(page?.querySelector(".settings-plugin-parts-heading")?.textContent).toBe(
    "MCP servers1",
  )
  const owner = page?.querySelector<HTMLButtonElement>("[data-plugin-owner]")
  expect(owner?.getAttribute("aria-label")).toBe("Open MCP servers")
  await act(async () => owner?.click())
  expect(opened).toEqual(["integrations"])
  await act(async () => back())
  expect(host.querySelector("[data-plugin-page]")).toBeNull()
})

it("[DRAWNICON-005|test|named-apps-have-their-own-icon] shows an app's own icon on its card and at the head of its page", async () => {
  await act(async () => root.render(<Harness mcp={listed} opened={[]} />))
  const drawing = (within: string) => host.querySelector(`${within} svg`)?.innerHTML
  const card = drawing('[data-plugin="app:student-workspace"]')
  expect(card).toBeTruthy()
  expect(card).not.toBe(drawing('[data-plugin="app:repo-butler"]'))
  await open("app:student-workspace")
  expect(drawing(".settings-plugin-head")).toBe(card)
})

it("[PLUGIN-022|test|app-page-settles-it] opens an app on its own settings, with no way on to another page", async () => {
  await act(async () => root.render(<Harness mcp={listed} opened={[]} />))
  await open("app:student-workspace")
  const page = host.querySelector("[data-plugin-page]")
  expect(page?.textContent).toContain("Local app · Version 1.3.0")
  expect(page?.querySelector("[data-plugin-owner]")).toBeNull()
  for (const part of ["open", "mount", "uninstall"])
    expect(
      page?.querySelector(`[data-installed-app-${part}="student-workspace"]`),
    ).not.toBeNull()
  await act(async () => back())
  await open("app:repo-butler")
  const unset = host.querySelector("[data-plugin-page]")
  expect(unset?.textContent).toContain("By butler.example.com · Version 0.1.0")
  expect(unset?.textContent).toContain("Setup didn’t finish")
  expect(unset?.querySelector("[data-installed-app-open]")).toBeNull()
  expect(unset?.querySelector("[data-installed-app-uninstall]")).not.toBeNull()
})

it("[PLUGIN-022|test|no-new-app-form] has no form that makes an app, and no menu on a card", async () => {
  const opened: SettingsTabId[] = []
  await act(async () => root.render(<Harness mcp={listed} opened={opened} />))
  const fields = [...host.querySelectorAll("input")].map((each) =>
    each.getAttribute("aria-label"),
  )
  expect(fields).toEqual(["Search plugins"])
  expect(host.querySelector('[aria-haspopup="menu"]')).toBeNull()
  await act(async () =>
    host.querySelector<HTMLButtonElement>("[data-plugins-add]")?.click(),
  )
  expect(opened).toEqual(["integrations"])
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
        mcp={servers(async () => ({ ok: false, failure: { kind: "not_allowed" } }))}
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
  header = null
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
      ["hooks:claude", "Hooks"],
      ["cookieHelper:0", "Cookie helper"],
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
    ["cookieHelper:0", "Cookie helper"],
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

const studentEntry: PluginCatalogueEntry = {
  pluginId: "student-workspace",
  name: "Student workspace",
  packageVersion: "0.1.0",
  digest: "d".repeat(64),
  description: "Courses and deadlines in one place.",
  trust: "nessa",
  requestedCapabilities: ["window.change"],
  desktop: [],
}

const labEntry: PluginCatalogueEntry = {
  pluginId: "lab-notes",
  name: "lab-notes",
  packageVersion: "0.4.2",
  digest: "e".repeat(64),
  trust: "team",
  requestedCapabilities: ["sessions.read"],
  desktop: [],
}

const packageOf = (entry: PluginCatalogueEntry): CheckedAppPackage => ({
  package: {
    manifest: btoa(entry.pluginId),
    assets: [{ path: "index.html", bytes: btoa(entry.name) }],
  },
  review: {
    pluginId: entry.pluginId,
    packageVersion: entry.packageVersion,
    entrypoint: "index.html",
    assetCount: 1,
    digest: entry.digest,
    requestedCapabilities: entry.requestedCapabilities,
    desktop: entry.desktop,
    views: [wholeAppView],
    trust: entry.trust,
    tools: [],
  },
})

function offering(
  entries: readonly PluginCatalogueEntry[],
  overrides: Partial<InstalledAppsGateway> = {},
) {
  const installed = new Map<string, InstalledPlugin>()
  const gateway = {
    installed: vi.fn(async () => [...installed.values()]),
    permissions: asksNothing,
    catalogue: vi.fn(async () => entries.filter((each) => !installed.has(each.pluginId))),
    catalogueRead: vi.fn(async (appId: string, digest: string) => {
      const entry = entries.find(
        (each) =>
          each.pluginId === appId && each.digest === digest && !installed.has(appId),
      )
      if (!entry)
        throw new NessaRpcError("plugin_not_installed", "not offered", undefined)
      return packageOf(entry)
    }),
    install: vi.fn(async (pkg: CheckedAppPackage["package"], digest: string) => {
      const entry = entries.find((each) => each.digest === digest)
      if (!entry || pkg.manifest !== btoa(entry.pluginId))
        throw new NessaRpcError("plugin_review_stale", "stale", undefined)
      const app = {
        pluginId: entry.pluginId,
        packageVersion: entry.packageVersion,
        digest,
        setup: { step: "live", trust: entry.trust },
        views: [],
        commands: [],
      } as InstalledPlugin
      installed.set(entry.pluginId, app)
      return app
    }),
    ...overrides,
  }
  return gateway as typeof gateway & InstalledAppsGateway
}

function Catalogued({
  gateway,
  installable = true,
  elsewhere = false,
  chooseAppFolder,
}: {
  gateway: InstalledAppsGateway | undefined
  chooseAppFolder?: ChooseAppFolder
  installable?: boolean
  elsewhere?: boolean
}) {
  return (
    <InstalledAppsProvider
      gateway={gateway}
      installable={installable}
      chooseAppFolder={chooseAppFolder}
      requestId={() => "r"}
    >
      {elsewhere ? null : (
        <SettingsHeaderPlace.Provider value={header}>
          <PluginsTab />
        </SettingsHeaderPlace.Provider>
      )}
      <Probe />
    </InstalledAppsProvider>
  )
}

it("[PLUGIN-017|test|server-names-its-workspace] names the workspace where a server is added only when there are several", async () => {
  const add = () => host.querySelector("[data-plugins-add]")?.textContent
  await act(async () => root.render(<Catalogued gateway={undefined} />))
  expect(add()).toBe("Add MCP server…")
  await act(async () =>
    root.render(
      <ActiveWorkspaceProvider controller={environmentsFixture().workspace}>
        <Catalogued gateway={undefined} />
      </ActiveWorkspaceProvider>,
    ),
  )
  expect(add()).toBe("Add MCP server for Personal…")
})

async function visitElsewhere(gateway: InstalledAppsGateway) {
  await act(async () => root.render(<Catalogued gateway={gateway} elsewhere />))
  await drawCatalogue(gateway)
  await settle()
}

async function drawCatalogue(
  gateway: InstalledAppsGateway | undefined,
  installable?: boolean,
) {
  await act(async () =>
    root.render(<Catalogued gateway={gateway} installable={installable} />),
  )
}

const section = (trust: "nessa" | "team") =>
  [...host.querySelectorAll(`[data-plugins-section="${trust}"] [data-plugin]`)].map(
    (card) => card.getAttribute("data-plugin"),
  )

const installedCards = () =>
  [...host.querySelectorAll("[data-plugins] > .settings-plugins-grid [data-plugin]")].map(
    (card) => card.getAttribute("data-plugin"),
  )

const studentId = `catalogue:student-workspace:${studentEntry.digest}`
const labId = `catalogue:lab-notes:${labEntry.digest}`

const addButton = () =>
  host.querySelector<HTMLButtonElement>("[data-plugin-page] [data-plugin-add]")

async function askAdd(id: string) {
  await open(id)
  await act(async () => addButton()?.click())
}

const settle = () =>
  act(async () => {
    await new Promise((resolve) => setTimeout(resolve, 0))
  })

const sheet = () => document.querySelector<HTMLElement>("[data-setup-sheet]")

async function pressAdd(id?: string) {
  if (id === undefined) await act(async () => addButton()?.click())
  else await askAdd(id)
  await vi.waitFor(async () => {
    await settle()
    expect(sheet()).not.toBeNull()
  })
}

async function answer(which: "accept" | "cancel") {
  await act(async () =>
    document.querySelector<HTMLButtonElement>(`[data-setup-${which}]`)?.click(),
  )
  await settle()
  await settle()
}

it("[PLUGIN-018|test|add-through-setup-sheet] lists what could be added under who vouches for it, with Add on its page and no control beside its card", async () => {
  await drawCatalogue(offering([studentEntry, labEntry]))
  expect(
    [...host.querySelectorAll(".settings-plugins-heading")].map(
      (each) => each.textContent,
    ),
  ).toEqual(["Installed", "Made by Nessa", "From your team"])
  expect(section("nessa")).toEqual([studentId])
  expect(section("team")).toEqual([labId])
  expect(openButton(studentId)?.getAttribute("aria-label")).toBe("Add Student workspace")
  expect(openButton(labId)?.getAttribute("aria-label")).toBe("Add Lab notes")
  expect(host.querySelectorAll("[data-plugins-section] button")).toHaveLength(2)
  await open(labId)
  expect(addButton()?.textContent).toBe("Add")
})

it("[PLUGIN-018|test|add-through-setup-sheet] opens the setup sheet with the trust tag, and Cancel sends nothing and gives Add its focus back", async () => {
  const gateway = offering([studentEntry, labEntry])
  await drawCatalogue(gateway)
  await pressAdd(studentId)
  expect(gateway.catalogueRead).toHaveBeenCalledWith(
    "student-workspace",
    studentEntry.digest,
  )
  expect(sheet()?.getAttribute("data-setup-digest")).toBe(studentEntry.digest)
  expect(sheet()?.querySelector("[data-setup-trust]")?.textContent).toBe("Made by Nessa")
  await answer("cancel")
  expect(sheet()).toBeNull()
  expect(gateway.install).not.toHaveBeenCalled()
  expect(document.activeElement).toBe(addButton())
  await act(async () => back())
  await pressAdd(labId)
  expect(sheet()?.querySelector("[data-setup-trust]")?.textContent).toBe(
    "Approved by your team",
  )
  await answer("cancel")
  await act(async () => back())
  expect(section("team")).toEqual([labId])
})

it("[PLUGIN-018|test|add-through-setup-sheet] installs the reviewed bytes, moves the card to Installed and focuses it on Back", async () => {
  const gateway = offering([studentEntry, labEntry])
  await drawCatalogue(gateway)
  await pressAdd(studentId)
  await answer("accept")
  expect(gateway.install).toHaveBeenCalledTimes(1)
  expect(gateway.install).toHaveBeenCalledWith(
    packageOf(studentEntry).package,
    studentEntry.digest,
    "r",
    { turnedOff: [], mountedSidebar: false },
  )
  await settle()
  await act(async () => back())
  expect(installedCards()).toEqual(["app:student-workspace"])
  expect(section("nessa")).toEqual([])
  expect(section("team")).toEqual([labId])
  expect(document.activeElement).toBe(openButton("app:student-workspace"))
})

it("[PLUGIN-018|test|add-through-setup-sheet] focuses the search when it hides the card just added", async () => {
  await drawCatalogue(
    offering([{ ...studentEntry, description: "Deadlines and study cards." }, labEntry]),
  )
  const field = host.querySelector<HTMLInputElement>('input[aria-label="Search plugins"]')
  await act(async () => {
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")?.set?.call(
      field,
      "deadlines",
    )
    field?.dispatchEvent(new Event("input", { bubbles: true }))
  })
  await pressAdd(studentId)
  await answer("accept")
  await settle()
  await act(async () => back())
  expect(installedCards()).toEqual([])
  expect(document.activeElement).toBe(
    host.querySelector('input[aria-label="Search plugins"]'),
  )
})

it("[PLUGIN-018|test|add-through-setup-sheet] has Add on the page of a plugin not installed, and the page becomes the installed app's", async () => {
  await drawCatalogue(offering([studentEntry, labEntry]))
  await open(studentId)
  const page = () => host.querySelector("[data-plugin-page]")
  expect(page()?.querySelector("[data-plugin-owner]")).toBeNull()
  expect(page()?.textContent).toContain("Courses and deadlines in one place.")
  expect(page()?.textContent).toContain("Open chats and web pages in Nessa’s window")
  await pressAdd()
  await answer("cancel")
  expect(document.activeElement).toBe(addButton())
  await pressAdd()
  await answer("accept")
  await settle()
  expect(page()?.getAttribute("data-plugin-page")).toBe("app:student-workspace")
  expect(addButton()).toBeNull()
  expect(page()?.querySelector('[data-installed-app="student-workspace"]')).not.toBeNull()
  expect(page()?.textContent).toContain("By Nessa")
  expect(document.activeElement).toBe(page()?.querySelector("#settings-heading"))
  await act(async () => back())
  expect(document.activeElement).toBe(openButton("app:student-workspace"))
})

it("[PLUGIN-018|test|catalogue-unread-said] says a refused or unanswered catalogue in its own sentence", async () => {
  const refusing = (cause: unknown) =>
    offering([], { catalogue: () => Promise.reject(cause) })
  const said = () => host.querySelector('[data-plugins-catalogue="unread"]')?.textContent
  await drawCatalogue(refusing(new NessaRpcError("not_allowed", "no", undefined)))
  expect(said()).toBe("Only an administrator can see the plugins you could add.")
  await drawCatalogue(refusing(new NessaRpcError("not_supported", "", undefined)))
  expect(said()).toBe("This gateway can’t list plugins to add right now.")
  await drawCatalogue(refusing(new Error("closed")))
  expect(said()).toBe("Couldn’t read the plugins you could add.")
  await drawCatalogue(offering([], { catalogue: pending }))
  expect(host.querySelector('[data-plugins-catalogue="reading"]')).not.toBeNull()
  await drawCatalogue(undefined)
  expect(host.querySelector("[data-plugins-catalogue]")).toBeNull()
})

it("[PLUGIN-018|test|catalogue-unread-said] draws nothing of a replaced gateway, even when it answers late", async () => {
  const late = held<readonly PluginCatalogueEntry[]>()
  await drawCatalogue(offering([studentEntry]))
  expect(section("nessa")).toEqual([studentId])
  painted.length = 0
  await drawCatalogue(offering([], { catalogue: late.promise }))
  await drawCatalogue(offering([], { catalogue: pending }))
  await act(async () => late.answer([labEntry]))
  expect(painted.length).toBeGreaterThan(0)
  expect(painted.flat()).toEqual([])
  expect(host.querySelector('[data-plugins-catalogue="reading"]')).not.toBeNull()
})

it("[PLUGIN-018|test|catalogue-read-listed-only] says a plugin is no longer offered, and reads the catalogue again", async () => {
  const entries = [studentEntry, labEntry]
  const gateway = offering(entries)
  await drawCatalogue(gateway)
  entries.splice(1, 1)
  await askAdd(labId)
  await settle()
  expect(host.querySelector("[data-plugins-refused]")?.textContent).toBe(
    "Lab notes isn’t offered any more.",
  )
  expect(section("team")).toEqual([])
  expect(sheet()).toBeNull()
  expect(gateway.install).not.toHaveBeenCalled()
})

it("[PLUGIN-018|test|add-through-setup-sheet] opens no sheet for a version read from a gateway since replaced", async () => {
  const reading = held<CheckedAppPackage>()
  const first = offering([studentEntry], { catalogueRead: reading.promise })
  await drawCatalogue(first)
  await askAdd(studentId)
  const second = offering([studentEntry])
  await drawCatalogue(second)
  await act(async () => reading.answer(packageOf(studentEntry)))
  await settle()
  expect(sheet()).toBeNull()
  expect(second.install).not.toHaveBeenCalled()
})

it("[PLUGIN-018|test|add-through-setup-sheet] offers no Add in a window that cannot install apps, and says where to", async () => {
  await drawCatalogue(offering([studentEntry]), false)
  expect(section("nessa")).toEqual([studentId])
  expect(openButton(studentId)?.getAttribute("aria-label")).toBe("Student workspace")
  expect(host.textContent).toContain("Plugins are added in the Nessa desktop app.")
  await open(studentId)
  expect(addButton()).toBeNull()
  expect(host.textContent).toContain("Plugins are added in the Nessa desktop app.")
})

const refusals = () =>
  [...host.querySelectorAll("[data-plugins-refused]")].map((each) => each.textContent)

function failing<T>() {
  let refuse: (cause: unknown) => void = () => {}
  const promise = () =>
    new Promise<T>((_, reject) => {
      refuse = reject
    })
  return { promise, refuse: (cause: unknown) => refuse(cause) }
}

it("[PLUGIN-018|test|add-through-setup-sheet] says nothing about a read a replaced gateway refused, and asks the new one nothing for it", async () => {
  const reading = failing<CheckedAppPackage>()
  await drawCatalogue(offering([studentEntry], { catalogueRead: reading.promise }))
  await askAdd(studentId)
  const second = offering([studentEntry])
  await drawCatalogue(second)
  await settle()
  const installed = vi.mocked(second.installed)
  const asked = installed.mock.calls.length
  await act(async () =>
    reading.refuse(new NessaRpcError("plugin_blocked", "", undefined)),
  )
  await settle()
  expect(refusals()).toEqual([])
  expect(installed).toHaveBeenCalledTimes(asked)
})

it("[PLUGIN-018|test|add-through-setup-sheet] drops a refusal shown for a gateway once it is replaced", async () => {
  const refusing = offering([studentEntry], {
    catalogueRead: () =>
      Promise.reject(new NessaRpcError("plugin_blocked", "", undefined)),
  })
  await drawCatalogue(refusing)
  await askAdd(studentId)
  await settle()
  expect(refusals()).toEqual([
    "Your team blocked Student workspace, so it can’t be added.",
  ])
  await drawCatalogue(offering([studentEntry]))
  await settle()
  expect(refusals()).toEqual([])
})

it("[PLUGIN-018|test|add-through-setup-sheet] still adds on a new gateway while a replaced one never answers", async () => {
  await drawCatalogue(offering([studentEntry], { catalogueRead: pending }))
  await askAdd(studentId)
  expect(addButton()?.textContent).toBe("Adding…")
  await drawCatalogue(offering([studentEntry, labEntry]))
  await settle()
  expect(openButton(studentId)?.textContent).not.toContain("Adding…")
  await pressAdd(labId)
  expect(sheet()?.getAttribute("data-setup-digest")).toBe(labEntry.digest)
  await answer("cancel")
})

it("[PLUGIN-018|test|add-through-setup-sheet] installs nothing on a gateway the package was not read from, and closes a sheet whose gateway was replaced", async () => {
  let context: InstalledAppsContextValue | undefined
  function Take() {
    context = useContext(InstalledAppsContext)
    return null
  }
  const drawTake = (gateway: InstalledAppsGateway) =>
    act(async () =>
      root.render(
        <InstalledAppsProvider gateway={gateway} installable requestId={() => "r"}>
          <Take />
        </InstalledAppsProvider>,
      ),
    )
  const first = offering([studentEntry])
  const second = offering([studentEntry])
  const read = packageOf(studentEntry)
  await drawTake(second)
  await settle()
  await expect(context?.setUp(first, read.package, read.review)).resolves.toBe(false)
  await expect(context?.update(first, read.package)).resolves.toBe(false)
  expect(sheet()).toBeNull()
  await drawTake(first)
  let asked: Promise<boolean> | undefined
  await act(async () => {
    asked = context?.setUp(first, read.package, read.review)
  })
  await settle()
  expect(sheet()).not.toBeNull()
  await drawTake(second)
  await expect(asked).resolves.toBe(false)
  expect(sheet()).toBeNull()
  expect(first.install).not.toHaveBeenCalled()
  expect(second.install).not.toHaveBeenCalled()
})

it("[PLUGIN-018|test|add-through-setup-sheet] shows an add under way on its card and on its page", async () => {
  await drawCatalogue(offering([studentEntry, labEntry], { catalogueRead: pending }))
  await askAdd(studentId)
  expect(addButton()?.textContent).toBe("Adding…")
  await act(async () => back())
  expect(openButton(studentId)?.textContent).toContain("Adding…")
  expect(openButton(labId)?.textContent).not.toContain("Adding…")
})

it("[PLUGIN-018|test|add-through-setup-sheet] says a refused add on its page, or by its card when it ends after Back", async () => {
  const reading = failing<CheckedAppPackage>()
  await drawCatalogue(
    offering([studentEntry, labEntry], { catalogueRead: reading.promise }),
  )
  const blocked = () =>
    act(async () => reading.refuse(new NessaRpcError("plugin_blocked", "", undefined)))
  const words = "Your team blocked Lab notes, so it can’t be added."
  await askAdd(labId)
  await blocked()
  await settle()
  expect(refusals()).toEqual([words])
  await act(async () => back())
  expect(refusals()).toEqual([])
  await askAdd(labId)
  await act(async () => back())
  await blocked()
  await settle()
  expect(refusals()).toEqual([words])
  expect(
    host.querySelector(`[data-plugin="${labId}"] [data-plugins-refused]`),
  ).not.toBeNull()
})

it("[PLUGIN-018|test|catalogue-leaves-out-installed] says nothing against a plugin another window installed first", async () => {
  const gateway = offering([studentEntry, labEntry])
  await drawCatalogue(gateway)
  await gateway.install(packageOf(labEntry).package, labEntry.digest, "other", {
    turnedOff: [],
    mountedSidebar: false,
  })
  await askAdd(labId)
  await settle()
  await settle()
  expect(refusals()).toEqual([])
  expect(host.querySelector('[data-plugin-page="app:lab-notes"]')).not.toBeNull()
  await act(async () => back())
  expect(installedCards()).toEqual(["app:lab-notes"])
  expect(section("team")).toEqual([])
  expect(refusals()).toEqual([])
})

it("[PLUGIN-018|test|add-through-setup-sheet] says the plugin is installed when only this computer's part failed", async () => {
  hostWindow.acceptAppSetup.mockRejectedValueOnce(new Error("no disk"))
  await drawCatalogue(offering([studentEntry]))
  await pressAdd(studentId)
  await answer("accept")
  await settle()
  expect(
    host.querySelector(
      '[data-plugin-page="app:student-workspace"] [data-plugins-refused]',
    )?.textContent,
  ).toBe(
    "Student workspace is installed, but this computer couldn’t finish setting it up. Open it from Settings › Plugins to try again.",
  )
  expect(refusals()).toHaveLength(1)
})

const installedStudent = (overrides: Partial<InstalledAppsGateway> = {}) => {
  const gateway = offering([studentEntry, labEntry], {
    uninstall: vi.fn(async () => {
      vi.mocked(gateway.installed).mockResolvedValue([])
    }),
    stop: vi.fn(async () => 0),
    ...overrides,
  })
  vi.mocked(gateway.installed).mockResolvedValue([
    { ...student, views: [wholeAppView] } as InstalledPlugin,
  ])
  return gateway
}

async function uninstallStudent() {
  await open("app:student-workspace")
  const button = host.querySelector<HTMLButtonElement>("[data-installed-app-uninstall]")
  button?.focus()
  await act(async () => button?.click())
  await settle()
  await act(async () =>
    document.querySelector<HTMLButtonElement>("[data-uninstall-confirm]")?.click(),
  )
  await settle()
  await settle()
}

it("[PLUGIN-022|test|uninstall-asks-first] closes the page of an uninstalled app and gives its focus to the search", async () => {
  const gateway = installedStudent()
  await drawCatalogue(gateway)
  await settle()
  await uninstallStudent()
  expect(gateway.uninstall).toHaveBeenCalledWith("student-workspace", "r")
  expect(host.querySelector("[data-plugin-page]")).toBeNull()
  expect(installedCards()).toEqual([])
  expect(document.activeElement?.getAttribute("aria-label")).toBe("Search plugins")
  expect(refusals()).toEqual([])
})

it("[PLUGIN-022|test|refusal-names-its-app] says a refusal on the app's page, on its card when it ends after Back, and under the list once the app went", async () => {
  const stopping = failing<number>()
  const gateway = installedStudent({
    uninstall: vi.fn(async () => {
      throw new NessaRpcError("audit_unavailable", "", undefined)
    }),
    stop: vi.fn(stopping.promise),
  })
  const unavailable = "Apps aren’t available on this gateway right now."
  vi.mocked(gateway.installed).mockResolvedValue([
    { ...student, views: [wholeAppView], sessions: 1, running: 1 } as InstalledPlugin,
  ])
  await drawCatalogue(gateway)
  await settle()
  await uninstallStudent()
  expect(
    host.querySelector("[data-plugin-page] [data-plugins-refused]")?.textContent,
  ).toBe(unavailable)
  await act(async () => back())
  expect(refusals()).toEqual([])

  await open("app:student-workspace")
  await act(async () =>
    host.querySelector<HTMLButtonElement>("[data-installed-app-stop]")?.click(),
  )
  await settle()
  await act(async () => back())
  await act(async () =>
    stopping.refuse(new NessaRpcError("audit_unavailable", "", undefined)),
  )
  await settle()
  expect(
    host.querySelector('[data-plugin="app:student-workspace"] [data-plugins-refused]')
      ?.textContent,
  ).toBe(unavailable)
  expect(refusals()).toHaveLength(1)

  hostWindow.removeInstalledApp.mockRejectedValueOnce(new Error("no disk"))
  gateway.uninstall = vi.fn(async () => {
    vi.mocked(gateway.installed).mockResolvedValue([])
  })
  await uninstallStudent()
  expect(installedCards()).toEqual([])
  expect(refusals()).toEqual(["That didn’t work. Try again."])
})

it("[PLUGIN-022|test|app-page-settles-it] reads the apps again on Try again after it could not", async () => {
  const gateway = offering([])
  vi.mocked(gateway.installed).mockRejectedValue(new Error("closed"))
  await drawCatalogue(gateway)
  await settle()
  expect(host.textContent).toContain("Couldn’t read Apps.")
  vi.mocked(gateway.installed).mockResolvedValue([student])
  await act(async () =>
    host.querySelector<HTMLButtonElement>("[data-plugins-again]")?.click(),
  )
  await settle()
  expect(installedCards()).toEqual(["app:student-workspace"])
  expect(host.querySelector("[data-plugins-again]")).toBeNull()
})

const studentPage = '[data-plugin-page="app:student-workspace"]'
const openApp = () =>
  host.querySelector<HTMLButtonElement>("[data-plugin-page] [data-installed-app-open]")
const studentRead = {
  read: async () => packageOf(studentEntry),
} satisfies Partial<InstalledAppsGateway>

it("[PLUGIN-022|test|one-change-at-a-time] still holds a change, and says why it failed, after the person left Plugins and came back", async () => {
  const uninstalling = failing<void>()
  const gateway = installedStudent({
    ...studentRead,
    uninstall: vi.fn(uninstalling.promise),
  })
  await drawCatalogue(gateway)
  await settle()
  await uninstallStudent()
  await visitElsewhere(gateway)
  await open("app:student-workspace")
  expect(openApp()?.disabled).toBe(true)
  await act(async () => openApp()?.click())
  expect(hostWindow.openInstalledApp).not.toHaveBeenCalled()
  await act(async () => root.render(<Catalogued gateway={gateway} elsewhere />))
  await act(async () =>
    uninstalling.refuse(new NessaRpcError("audit_unavailable", "", undefined)),
  )
  await drawCatalogue(gateway)
  await settle()
  expect(refusals()).toEqual(["Apps aren’t available on this gateway right now."])
  await open("app:student-workspace")
  expect(openApp()?.disabled).toBe(false)
})

it("[PLUGIN-022|test|refusal-names-its-app] keeps a refusal that ended while another plugin's page was open until it is seen", async () => {
  const stopping = failing<number>()
  const gateway = installedStudent({ stop: vi.fn(stopping.promise) })
  vi.mocked(gateway.installed).mockResolvedValue([
    { ...student, views: [wholeAppView], sessions: 1, running: 1 } as InstalledPlugin,
  ])
  await drawCatalogue(gateway)
  await settle()
  await open("app:student-workspace")
  await act(async () =>
    host.querySelector<HTMLButtonElement>("[data-installed-app-stop]")?.click(),
  )
  await act(async () => back())
  await open(labId)
  await act(async () =>
    stopping.refuse(new NessaRpcError("audit_unavailable", "", undefined)),
  )
  await settle()
  expect(refusals()).toEqual([])
  await act(async () => back())
  expect(
    host.querySelector('[data-plugin="app:student-workspace"] [data-plugins-refused]'),
  ).not.toBeNull()
  await open(labId)
  await act(async () => back())
  expect(refusals()).toEqual([])
})

it("[PLUGIN-022|test|replaced-gateway-changes-nothing] opens and removes nothing here when a replaced gateway answers late", async () => {
  const reading = held<CheckedAppPackage>()
  const opened = installedStudent({ read: reading.promise })
  await drawCatalogue(opened)
  await settle()
  await open("app:student-workspace")
  await act(async () => openApp()?.click())
  const uninstalling = held<void>()
  const second = installedStudent({ uninstall: vi.fn(uninstalling.promise) })
  await drawCatalogue(second)
  await act(async () => reading.answer(packageOf(studentEntry)))
  await settle()
  expect(hostWindow.placeInstalledApp).not.toHaveBeenCalled()
  expect(hostWindow.openInstalledApp).not.toHaveBeenCalled()
  await uninstallStudent()
  expect(second.uninstall).toHaveBeenCalledTimes(1)
  await drawCatalogue(installedStudent())
  await act(async () => uninstalling.answer(undefined))
  await settle()
  expect(hostWindow.removeInstalledApp).not.toHaveBeenCalled()
  expect(refusals()).toEqual([])
})

it("[PLUGIN-022|test|replaced-gateway-changes-nothing] draws no app of a replaced gateway, and closes the question asked about one", async () => {
  await drawCatalogue(installedStudent())
  await settle()
  await open("app:student-workspace")
  await act(async () =>
    host.querySelector<HTMLButtonElement>("[data-installed-app-uninstall]")?.click(),
  )
  await settle()
  expect(document.querySelector("[data-uninstall-app]")).not.toBeNull()
  const second = installedStudent()
  vi.mocked(second.installed).mockRejectedValue(new Error("closed"))
  await drawCatalogue(second)
  await settle()
  expect(document.querySelector("[data-uninstall-app]")).toBeNull()
  expect(installedCards()).toEqual([])
  expect(host.textContent).toContain("Couldn’t read Apps.")
})

const servedEntry: PluginCatalogueEntry = {
  ...studentEntry,
  requestedCapabilities: ["sessions.read"],
}

function offeringServer(issue: () => Promise<never>) {
  hostWindow.installedAppGrants.mockResolvedValue({
    requested: ["localCode"],
    granted: ["localCode"],
  })
  const served = packageOf(servedEntry)
  const pkg: CheckedAppPackage = {
    ...served,
    review: { ...served.review, server: { entry: "main.mjs", runtime: "node" } },
  }
  return offering([servedEntry], {
    catalogueRead: vi.fn(async () => pkg),
    issueCredential: vi.fn(issue),
    ...studentRead,
  })
}

it("[PLUGIN-022|test|one-change-at-a-time] counts an add as the change that runs until the app holds its credential, and says it when that failed", async () => {
  const issuing = failing<never>()
  await drawCatalogue(offeringServer(issuing.promise))
  await pressAdd(studentId)
  await answer("accept")
  await settle()
  expect(host.querySelector(studentPage)).not.toBeNull()
  expect(openApp()?.disabled).toBe(true)
  await act(async () => issuing.refuse(new Error("closed")))
  await settle()
  expect(refusals()).toEqual([
    "Student workspace is installed, but this computer couldn’t finish setting it up. Open it from Settings › Plugins to try again.",
  ])
  expect(openApp()?.disabled).toBe(false)
  hostWindow.installedAppGrants.mockResolvedValue({ requested: [], granted: [] })
  await act(async () => openApp()?.click())
  await settle()
  expect(hostWindow.openInstalledApp).toHaveBeenCalledTimes(1)
  expect(refusals()).toEqual([])
})

const notFinished =
  "Student workspace is installed, but this computer couldn’t finish setting it up. Open it from Settings › Plugins to try again."

it("[PLUGIN-022|test|one-change-at-a-time] says it when this computer could not tell whether an added app may run", async () => {
  const gateway = offeringServer(() => Promise.reject(new Error("closed")))
  await drawCatalogue(gateway)
  await pressAdd(studentId)
  hostWindow.installedAppGrants.mockRejectedValue(new Error("no host"))
  await answer("accept")
  await settle()
  hostWindow.installedAppGrants.mockResolvedValue({ requested: [], granted: [] })
  expect(gateway.issueCredential).not.toHaveBeenCalled()
  expect(refusals()).toEqual([notFinished])
})

it("[PLUGIN-018|test|add-through-setup-sheet] opens the setup sheet of an add whose person left Plugins and came back", async () => {
  const reading = held<CheckedAppPackage>()
  const gateway = offering([studentEntry], { catalogueRead: reading.promise })
  await drawCatalogue(gateway)
  await askAdd(studentId)
  await visitElsewhere(gateway)
  expect(openButton(studentId)?.textContent).toContain("Adding…")
  await act(async () => reading.answer(packageOf(studentEntry)))
  await vi.waitFor(async () => {
    await settle()
    expect(sheet()).not.toBeNull()
  })
  await answer("accept")
  await settle()
  expect(installedCards()).toEqual(["app:student-workspace"])
})

it("[PLUGIN-022|test|replaced-gateway-changes-nothing] places no app a replaced gateway installed late, and opens none it was placing", async () => {
  const installing = held<InstalledPlugin>()
  await drawCatalogue(offering([studentEntry], { install: vi.fn(installing.promise) }))
  await pressAdd(studentId)
  await answer("accept")
  await drawCatalogue(installedStudent(studentRead))
  await act(async () => installing.answer(student as InstalledPlugin))
  await settle()
  expect(hostWindow.acceptAppSetup).not.toHaveBeenCalled()

  const placing = held<undefined>()
  hostWindow.placeInstalledApp.mockImplementationOnce(placing.promise)
  await open("app:student-workspace")
  await act(async () => openApp()?.click())
  await settle()
  expect(hostWindow.placeInstalledApp).toHaveBeenCalledTimes(1)
  await drawCatalogue(installedStudent())
  await act(async () => placing.answer(undefined))
  await settle()
  expect(hostWindow.openInstalledApp).not.toHaveBeenCalled()
})

it("[PLUGIN-022|test|uninstall-asks-first] gives the search the focus that went with a card, and takes none that did not", async () => {
  const leaving = async (from: () => void) => {
    const uninstalling = held<void>()
    const gateway = installedStudent({ uninstall: vi.fn(uninstalling.promise) })
    await drawCatalogue(gateway)
    await settle()
    await uninstallStudent()
    await act(async () => back())
    expect(document.activeElement).toBe(openButton("app:student-workspace"))
    await act(async () => from())
    vi.mocked(gateway.installed).mockResolvedValue([])
    await act(async () => uninstalling.answer(undefined))
    await settle()
    expect(installedCards()).toEqual([])
    return document.activeElement
  }
  const search = () => host.querySelector('input[aria-label="Search plugins"]')
  expect(await leaving(() => {})).toBe(search())
  expect(await leaving(() => openButton("app:student-workspace")?.blur())).toBe(
    document.body,
  )
})

it("[PLUGIN-022|test|app-page-settles-it] reads the apps again on coming back, and again when a change started while they were read", async () => {
  const gateway = installedStudent(studentRead)
  await drawCatalogue(gateway)
  await settle()
  vi.mocked(gateway.installed).mockResolvedValue([])
  await visitElsewhere(gateway)
  expect(installedCards()).toEqual([])

  vi.mocked(gateway.installed).mockResolvedValue([
    { ...student, views: [wholeAppView] } as InstalledPlugin,
  ])
  await visitElsewhere(gateway)
  const stale = held<readonly InstalledPlugin[]>()
  vi.mocked(gateway.installed).mockImplementationOnce(stale.promise)
  await act(async () => root.render(<Catalogued gateway={gateway} elsewhere />))
  await drawCatalogue(gateway)
  await open("app:student-workspace")
  await act(async () => openApp()?.click())
  const asked = vi.mocked(gateway.installed).mock.calls.length
  await act(async () => stale.answer([]))
  await settle()
  expect(gateway.installed).toHaveBeenCalledTimes(asked + 1)
  expect(host.querySelector(studentPage)).not.toBeNull()
})

it("[PLUGIN-018|test|catalogue-leaves-out-installed] forgets a refused add once the plugin is installed", async () => {
  const gateway = offering([studentEntry], {
    catalogueRead: () =>
      Promise.reject(new NessaRpcError("plugin_exists", "", undefined)),
  })
  await drawCatalogue(gateway)
  await askAdd(studentId)
  await settle()
  expect(refusals()).toHaveLength(1)
  vi.mocked(gateway.catalogue).mockResolvedValue([])
  vi.mocked(gateway.installed).mockResolvedValue([student as InstalledPlugin])
  await visitElsewhere(gateway)
  expect(refusals()).toEqual([])
  vi.mocked(gateway.catalogue).mockResolvedValue([studentEntry])
  vi.mocked(gateway.installed).mockResolvedValue([])
  await visitElsewhere(gateway)
  expect(openButton(studentId)).not.toBeNull()
  expect(refusals()).toEqual([])
})

it.each([
  ["the credential is asked for", "installedAppGrants", 0],
  ["it is stopped", "runningInstalledApps", 0],
  ["it is opened again", "stopInstalledApp", 1],
] as const)(
  "[PLUGIN-022|test|replaced-gateway-changes-nothing] goes no further when the gateway is replaced before %s",
  async (_step, gate, stops) => {
    const issued = {
      requestId: "r",
      appId: "student-workspace",
      credentialId: "c",
      credential: "s",
      capabilities: [],
      expiresAt: 1,
    }
    const issue = vi.fn(async () => issued)
    const gateway = offeringServer(issue as never)
    hostWindow.runningInstalledApps.mockResolvedValue(["student-workspace"])
    await drawCatalogue(gateway)
    await pressAdd(studentId)
    const step = held<never>()
    const waiting = hostWindow[gate] as Mock<(...args: unknown[]) => Promise<unknown>>
    waiting.mockImplementationOnce(step.promise)
    await answer("accept")
    await settle()
    await drawCatalogue(offering([]))
    await act(async () =>
      step.answer(
        (gate === "installedAppGrants"
          ? { requested: ["localCode"], granted: ["localCode"] }
          : gate === "runningInstalledApps"
            ? ["student-workspace"]
            : undefined) as never,
      ),
    )
    await settle()
    hostWindow.runningInstalledApps.mockResolvedValue([])
    hostWindow.installedAppGrants.mockResolvedValue({ requested: [], granted: [] })
    expect(gateway.issueCredential).toHaveBeenCalledTimes(
      gate === "installedAppGrants" ? 0 : 1,
    )
    expect(hostWindow.stopInstalledApp).toHaveBeenCalledTimes(stops)
    expect(hostWindow.openInstalledApp).not.toHaveBeenCalled()
  },
)

async function addFrom(folder: ChooseAppFolder, gateway: InstalledAppsGateway) {
  await act(async () =>
    root.render(<Catalogued gateway={gateway} chooseAppFolder={folder} />),
  )
  await settle()
  await openAddMenu()
  await act(async () => addItem("folder")?.click())
  await settle()
  await settle()
}

async function openAddMenu() {
  await act(async () => host.querySelector("input")?.focus())
  await act(async () =>
    host
      .querySelector<HTMLButtonElement>("[data-plugins-add]")
      ?.dispatchEvent(
        new MouseEvent("pointerdown", { bubbles: true, cancelable: true, button: 0 }),
      ),
  )
}

const addItem = (what: "folder" | "server") =>
  document.querySelector<HTMLElement>(`[data-plugins-add-${what}]`)

const refusedWords = () => host.querySelector("[data-plugins-refused]")?.textContent

it("[PLUGIN-023|test|folder-through-setup-sheet] adds an app from a folder through the setup sheet, as a local app", async () => {
  const local = { ...labEntry, trust: "local" as const }
  const { package: pkg, review } = packageOf(labEntry)
  const gateway = offering([labEntry], {
    review: vi.fn(async () => ({ ...review, trust: local.trust })),
  })
  await addFrom(async () => pkg, gateway)
  await vi.waitFor(async () => {
    await settle()
    expect(sheet()).not.toBeNull()
  })
  expect(sheet()?.querySelector("[data-setup-trust]")?.textContent).toContain(
    "A local app",
  )
  expect(gateway.install).not.toHaveBeenCalled()
  await answer("accept")
  await settle()
  expect(gateway.install).toHaveBeenCalledWith(pkg, labEntry.digest, "r", {
    turnedOff: [],
    mountedSidebar: false,
  })
  expect(installedCards()).toEqual(["app:lab-notes"])
  expect(refusedWords()).toBeUndefined()
})

it("[PLUGIN-023|test|folder-updates-installed] updates an app that is already installed", async () => {
  const { package: pkg, review } = packageOf(labEntry)
  const app = {
    pluginId: "lab-notes",
    packageVersion: "0.4.1",
    digest: "d".repeat(64),
    setup: { step: "live", trust: "local" },
  } as InstalledPlugin
  const update = vi.fn(async () => ({ kind: "updated" as const, app, review }))
  const gateway = offering([labEntry], {
    review: vi.fn(async () => review),
    installed: vi.fn(async () => [app]),
    update,
  })
  await addFrom(async () => pkg, gateway)
  expect(update).toHaveBeenCalledWith(pkg, "r")
  expect(gateway.install).not.toHaveBeenCalled()
})

it("[PLUGIN-023|test|folder-refusal-said] says why a folder holds no app, and nothing when the picker is cancelled", async () => {
  const review = vi.fn()
  const gateway = offering([labEntry], { review })
  await addFrom(async () => Promise.reject("app_folder_no_app"), gateway)
  expect(refusedWords()).toBe(
    "There’s no app in that folder. An app’s folder has a file named manifest.json.",
  )
  await addFrom(async () => null, gateway)
  expect(refusedWords()).toBeUndefined()
  expect(review).not.toHaveBeenCalled()
})

it("[PLUGIN-023|test|folder-unfinished-said] sends an app whose setup did not finish to be uninstalled first", async () => {
  const { package: pkg, review } = packageOf(labEntry)
  const update = vi.fn()
  const gateway = offering([labEntry], {
    review: vi.fn(async () => review),
    installed: vi.fn(async () => [
      {
        pluginId: "lab-notes",
        packageVersion: "0.4.1",
        digest: "d".repeat(64),
        setup: { step: "row", trust: "local" },
      } as InstalledPlugin,
    ]),
    update,
  })
  await addFrom(async () => pkg, gateway)
  expect(refusedWords()).toBe(
    "The setup of Lab notes didn’t finish. Uninstall it, then add it again.",
  )
  expect(update).not.toHaveBeenCalled()
})

it("[PLUGIN-023|test|replaced-gateway-changes-nothing] places nothing here for an update a replaced gateway answers late", async () => {
  const { package: pkg, review } = packageOf(labEntry)
  const app = {
    pluginId: "lab-notes",
    packageVersion: "0.4.1",
    digest: "d".repeat(64),
    setup: { step: "live", trust: "local" },
  } as InstalledPlugin
  let answer: (update: {
    kind: "updated"
    app: InstalledPlugin
    review: typeof review
  }) => void = () => {}
  const first = offering([labEntry], {
    review: vi.fn(async () => review),
    installed: vi.fn(async () => [app]),
    update: vi.fn(
      () =>
        new Promise<never>((resolve) => {
          answer = resolve as unknown as typeof answer
        }),
    ),
  })
  await addFrom(async () => pkg, first)
  expect(first.update).toHaveBeenCalledTimes(1)
  hostWindow.acceptAppSetup.mockClear()
  await drawCatalogue(offering([labEntry]))
  await act(async () => answer({ kind: "updated", app, review }))
  await settle()
  expect(hostWindow.acceptAppSetup).not.toHaveBeenCalled()
  expect(refusedWords()).toBeUndefined()
})

it("[PLUGIN-023|test|replaced-gateway-changes-nothing] reads no folder into a gateway that replaced the one asked", async () => {
  let choose: (pkg: CheckedAppPackage["package"]) => void = () => {}
  const first = offering([labEntry], { review: vi.fn() })
  await addFrom(
    () =>
      new Promise((resolve) => {
        choose = resolve
      }),
    first,
  )
  const second = offering([labEntry], { review: vi.fn() })
  await drawCatalogue(second)
  await act(async () => choose(packageOf(labEntry).package))
  await settle()
  expect(first.review).not.toHaveBeenCalled()
  expect(second.review).not.toHaveBeenCalled()
  expect(refusedWords()).toBeUndefined()
})

function permitting(
  permissions: InstalledAppsGateway["permissions"],
  setPermission: InstalledAppsGateway["setPermission"] = pending,
) {
  return {
    installed: async () => [student],
    catalogue: async () => [],
    read: vi.fn(
      async () =>
        ({
          package: {},
          review: { digest: student.digest, requestedCapabilities: [], tools: [] },
        }) as unknown as CheckedAppPackage,
    ),
    permissions: vi.fn(permissions),
    setPermission: vi.fn(setPermission),
  } as Partial<InstalledAppsGateway> as InstalledAppsGateway
}

const permission = (name: string) =>
  host.querySelector<HTMLElement>(`[data-app-permission="${name}"]`)
const switchOf = (name: string) =>
  permission(name)?.querySelector<HTMLButtonElement>('[role="switch"]')
const isOn = (name: string) => switchOf(name)?.getAttribute("aria-checked")
const press = (name: string) => act(async () => switchOf(name)?.click())

async function openStudent(gateway: InstalledAppsGateway) {
  await drawCatalogue(gateway)
  await open("app:student-workspace")
}

const everyNormalAsk = [
  "sessions.read",
  "sessions.change",
  "issues.read",
  "issues.change",
  "artifacts.change",
  "records.change",
  "window.change",
] as const

it("[PLUGIN-019|test|critical-never-folded] draws each permission on its own, critical ones on cards of their own", async () => {
  await openStudent(
    permitting(async () => ({
      requested: [
        ...everyNormalAsk,
        "issues.read.everywhere",
        "sessions.change.everywhere",
      ],
      turnedOff: ["sessions.change.everywhere", "sessions.change"],
    })),
  )
  expect(everyNormalAsk.map(isOn)).toEqual(
    everyNormalAsk.map((n) => String(n !== "sessions.change")),
  )
  expect([isOn("issues.read.everywhere"), isOn("sessions.change.everywhere")]).toEqual([
    "true",
    "false",
  ])
  for (const name of ["issues.read.everywhere", "sessions.change.everywhere"]) {
    const card = permission(name)?.closest('[data-tone="critical"]')
    expect(card?.querySelectorAll("[data-app-permission]")).toHaveLength(1)
  }
  expect(permission("sessions.read")?.closest('[data-tone="critical"]')).toBeNull()
  const page = host.querySelector('[data-app-permissions="read"]')
  expect(page?.firstElementChild?.textContent).toContain(
    "out and stops the chats it is running",
  )
})

it("[PLUGIN-019|test|one-change-at-a-time] waits for the gateway's answer and sends no second change", async () => {
  let answer: (off: ["sessions.change"]) => void = () => {}
  let off: readonly "sessions.change"[] = []
  const gateway = permitting(
    async () => ({
      requested: ["sessions.read", "sessions.change"],
      turnedOff: [...off],
    }),
    () => new Promise((resolve) => (answer = resolve)),
  )
  await openStudent(gateway)
  switchOf("sessions.change")?.focus()
  await press("sessions.change")
  await press("sessions.change")
  await press("sessions.read")
  expect(gateway.setPermission).toHaveBeenCalledExactlyOnceWith(
    "student-workspace",
    "sessions.change",
    false,
    "r",
  )
  expect(isOn("sessions.change")).toBe("true")
  expect(permission("sessions.change")?.getAttribute("aria-busy")).toBe("true")
  expect(permission("sessions.read")?.getAttribute("aria-busy")).toBeNull()
  expect(switchOf("sessions.read")?.getAttribute("aria-disabled")).toBe("true")
  off = ["sessions.change"]
  await act(async () => answer(["sessions.change"]))
  expect(isOn("sessions.change")).toBe("false")
  expect(permission("sessions.change")?.getAttribute("aria-busy")).toBeNull()
  expect(document.activeElement).toBe(switchOf("sessions.change"))
  expect(gateway.permissions).toHaveBeenCalledTimes(2)
})

it("[PLUGIN-019|test|failed-change-keeps-the-answer] says a change failed and shows what the gateway holds", async () => {
  await openStudent(
    permitting(
      async () => ({ requested: ["sessions.change"], turnedOff: [] }),
      async () => {
        throw new NessaRpcError("audit_unavailable", "no", undefined)
      },
    ),
  )
  await press("sessions.change")
  expect(isOn("sessions.change")).toBe("true")
  expect(
    permission("sessions.change")?.querySelector('[role="alert"]')?.textContent,
  ).toBe("That didn’t finish, and it may be signed out. Try again.")
})

it("[PLUGIN-019|test|failed-change-keeps-the-answer] still says so when it cannot read them again", async () => {
  let gone = false
  const refuse = async () => {
    if (gone) throw new Error("gone")
    return { requested: ["sessions.change" as const], turnedOff: [] }
  }
  await openStudent(
    permitting(refuse, async () => {
      gone = true
      throw new Error("gone")
    }),
  )
  await press("sessions.change")
  expect(isOn("sessions.change")).toBe("true")
  expect(permission("sessions.change")?.querySelector('[role="alert"]')).not.toBeNull()
})

it("[PLUGIN-019|test|off-ends-its-reach] replaces the sign-in this computer keeps for a plugin's own program, and says when it could not", async () => {
  hostWindow.installedAppGrants.mockResolvedValue({
    requested: ["localCode"],
    granted: ["localCode"],
  })
  let off: "sessions.change"[] = []
  const gateway = {
    ...permitting(
      async () => ({
        requested: ["sessions.read", "sessions.change"],
        turnedOff: [...off],
      }),
      async () => (off = ["sessions.change"]),
    ),
    read: async () =>
      ({
        package: {},
        review: {
          digest: student.digest,
          server: {},
          requestedCapabilities: ["sessions.read", "sessions.change"],
        },
      }) as unknown as CheckedAppPackage,
    issueCredential: vi.fn(
      async () =>
        ({ credential: "newer", expiresAtSeconds: 1 }) as PluginsIssueCredentialResult,
    ),
  } as Partial<InstalledAppsGateway> as InstalledAppsGateway
  await openStudent(gateway)
  hostWindow.handInstalledAppCredential
    .mockClear()
    .mockRejectedValueOnce(new Error("disk"))
  await press("sessions.change")
  expect(isOn("sessions.change")).toBe("false")
  const failed = host.querySelector('[role="alert"] [data-app-sign-in="failed"]')
  expect(failed?.textContent).toContain("may be signed out or stopped")
  hostWindow.handInstalledAppCredential.mockClear()
  const again = failed?.querySelector("button")
  again?.focus()
  await act(async () => again?.click())
  expect(host.querySelector("[data-app-sign-in]")).toBeNull()
  expect(document.activeElement).toBe(host.querySelector("[data-app-permissions]"))
  expect(hostWindow.handInstalledAppCredential).toHaveBeenCalledExactlyOnceWith(
    "student-workspace",
    "newer",
    1,
  )
  hostWindow.installedAppGrants.mockResolvedValue({ requested: [], granted: [] })
})

it("[PLUGIN-019|test|off-ends-its-reach] leaves a plugin's own program alone when the gateway refused the change untouched", async () => {
  const gateway = permitting(
    async () => ({ requested: ["sessions.change"], turnedOff: [] }),
    async () => {
      throw new NessaRpcError("plugin_permission_not_requested", "not asked for")
    },
  )
  await openStudent(gateway)
  hostWindow.handInstalledAppCredential.mockClear()
  hostWindow.stopInstalledApp.mockClear()
  await press("sessions.change")
  expect(permission("sessions.change")?.querySelector('[role="alert"]')).not.toBeNull()
  expect(gateway.read).not.toHaveBeenCalled()
  expect(hostWindow.handInstalledAppCredential).not.toHaveBeenCalled()
  expect(hostWindow.stopInstalledApp).not.toHaveBeenCalled()
})

it("[PLUGIN-019|test|off-ends-its-reach] asks a new gateway for no sign-in when a change made on the one before it is answered late", async () => {
  const late = held<readonly "sessions.change"[]>()
  const read = async () => ({ requested: ["sessions.change" as const], turnedOff: [] })
  await openStudent(permitting(read, late.promise))
  await press("sessions.change")
  const second = permitting(read)
  await openStudent(second)
  await settle()
  const asked = vi.mocked(second.permissions).mock.calls.length
  hostWindow.installedAppGrants.mockClear()
  await act(async () => late.answer(["sessions.change"]))
  await settle()
  expect(hostWindow.installedAppGrants).not.toHaveBeenCalled()
  expect(second.permissions).toHaveBeenCalledTimes(asked)
  expect(isOn("sessions.change")).toBe("true")
})

it("[PLUGIN-019|test|unread-is-not-off] says it could not read them, and reads again when asked", async () => {
  let fails = true
  await openStudent(
    permitting(async () => {
      if (fails) throw new Error("gone")
      return { requested: ["sessions.change"], turnedOff: [] }
    }),
  )
  const unread = host.querySelector('[data-app-permissions="unread"]')
  expect(unread?.textContent).toContain("Couldn’t read these")
  expect(unread?.querySelector('[role="switch"]')).toBeNull()
  fails = false
  const again = unread?.querySelector("button")
  again?.focus()
  await act(async () => again?.click())
  expect(isOn("sessions.change")).toBe("true")
  expect(document.activeElement).toBe(host.querySelector("[data-app-permissions]"))
})

it("[PLUGIN-019|test|asked-for-nothing] says so for a plugin that asked for nothing", async () => {
  await openStudent(permitting(async () => ({ requested: [], turnedOff: [] })))
  const none = host.querySelector('[data-app-permissions="none"]')
  expect(none?.textContent).toContain("asks for nothing in Nessa.")
  expect(none?.querySelector('[role="switch"]')).toBeNull()
})

function shippedNewer(overrides: Partial<InstalledAppsGateway> = {}) {
  let held = {
    pluginId: "student-workspace",
    packageVersion: "0.0.9",
    digest: "c".repeat(64),
    setup: { step: "live", trust: "nessa" },
    views: [],
    commands: [],
  } as InstalledPlugin
  return offering([studentEntry], {
    installed: vi.fn(async () => [held]),
    catalogue: vi.fn(async () =>
      held.digest === studentEntry.digest
        ? []
        : [{ ...studentEntry, replaces: held.digest }],
    ),
    catalogueRead: vi.fn(async () => packageOf(studentEntry)),
    update: vi.fn(async () => {
      held = {
        ...held,
        packageVersion: studentEntry.packageVersion,
        digest: studentEntry.digest,
      }
      return {
        kind: "updated" as const,
        app: held,
        review: packageOf(studentEntry).review,
      }
    }),
    ...overrides,
  })
}

const updateButton = () =>
  host.querySelector<HTMLButtonElement>("[data-plugin-page] [data-plugin-update]")

it("[PLUGIN-020|test|update-pressed-not-automatic] updates an app Nessa made to the shipped version when Update is pressed", async () => {
  const gateway = shippedNewer()
  await drawCatalogue(gateway)
  const card = () => host.querySelector('[data-plugin="app:student-workspace"]')
  expect(card()?.textContent).toContain("Update available")
  expect(section("nessa")).toEqual([])
  await open("app:student-workspace")
  const page = () => host.querySelector("[data-plugin-page]")
  expect(page()?.textContent).toContain("Version 0.1.0 is ready.")
  expect(gateway.update).not.toHaveBeenCalled()

  await act(async () => updateButton()?.click())
  await settle()
  await settle()
  expect(gateway.catalogueRead).toHaveBeenCalledWith(
    "student-workspace",
    studentEntry.digest,
  )
  expect(gateway.update).toHaveBeenCalledTimes(1)
  expect(gateway.update).toHaveBeenCalledWith(packageOf(studentEntry).package, "r")
  expect(gateway.install).not.toHaveBeenCalled()
  expect(page()?.getAttribute("data-plugin-page")).toBe("app:student-workspace")
  expect(updateButton()).toBeNull()
  expect(page()?.textContent).not.toContain("is ready")
  expect(document.activeElement).toBe(page()?.querySelector("#settings-heading"))
  await act(async () => back())
  expect(card()?.textContent).toContain("App")
})

it("[PLUGIN-022|test|replaced-gateway-changes-nothing] updates on a new gateway when the one before never answered an update", async () => {
  const first = shippedNewer({ update: vi.fn(pending) })
  await drawCatalogue(first)
  await open("app:student-workspace")
  await act(async () => updateButton()?.click())
  expect(first.update).toHaveBeenCalledTimes(1)
  const second = shippedNewer()
  await drawCatalogue(second)
  await settle()
  await open("app:student-workspace")
  await act(async () => updateButton()?.click())
  await settle()
  expect(second.update).toHaveBeenCalledTimes(1)
  expect(updateButton()).toBeNull()
})

it("[PLUGIN-020|test|update-pressed-not-automatic] shows an update under way on its page and on its card", async () => {
  await drawCatalogue(shippedNewer({ catalogueRead: pending }))
  await open("app:student-workspace")
  const line = host.querySelector(".settings-plugin-about")?.textContent
  await act(async () => updateButton()?.click())
  expect(updateButton()?.textContent).toBe("Updating…")
  expect(host.querySelector(".settings-plugin-about")?.textContent).toBe(line)
  await act(async () => back())
  expect(openButton("app:student-workspace")?.textContent).toContain("Updating…")
})

it("[PLUGIN-020|test|update-refusal-said] says a refused update on the app's page and keeps Update there", async () => {
  const gateway = shippedNewer({
    update: vi.fn(() => Promise.reject(new Error("closed"))),
  })
  await drawCatalogue(gateway)
  await open("app:student-workspace")
  await act(async () => updateButton()?.click())
  await settle()
  await settle()
  expect(refusals()).toHaveLength(1)
  expect(updateButton()?.textContent).toBe("Update")
  expect(document.activeElement).toBe(updateButton())
})

it("[PLUGIN-020|test|update-pressed-not-automatic] has no Update where apps cannot be installed, and says where to", async () => {
  await drawCatalogue(shippedNewer(), false)
  await open("app:student-workspace")
  expect(updateButton()).toBeNull()
  expect(host.querySelector("[data-plugin-page]")?.textContent).toContain(
    "Version 0.1.0 is ready. Update it in the Nessa desktop app.",
  )
})

it("[PLUGIN-020|test|updates-in-place] asks on the setup sheet when the version asks for more, and Cancel updates nothing", async () => {
  const review = packageOf(studentEntry).review
  const gateway = shippedNewer()
  const update = gateway.update
  const asking = shippedNewer({
    update: vi.fn(async (pkg, requestId, approval) =>
      approval === undefined
        ? ({ kind: "asked", review, turnedOff: [], added: [] } as const)
        : update(pkg, requestId, approval),
    ),
    installed: gateway.installed,
    catalogue: gateway.catalogue,
  })
  await drawCatalogue(asking)
  await open("app:student-workspace")
  const press = async () => {
    await act(async () => updateButton()?.click())
    await vi.waitFor(async () => {
      await settle()
      expect(sheet()).not.toBeNull()
    })
  }
  await press()
  await answer("cancel")
  expect(asking.update).toHaveBeenCalledTimes(1)
  expect(update).not.toHaveBeenCalled()
  expect(document.activeElement).toBe(updateButton())
  expect(refusals()).toEqual([])
  await press()
  await answer("accept")
  await settle()
  expect(update).toHaveBeenCalledTimes(1)
  expect(updateButton()).toBeNull()
  expect(document.activeElement).toBe(host.querySelector("#settings-heading"))
})

it("[PLUGIN-020|test|update-refusal-said] still says an answer was lost when the update turns out to have landed", async () => {
  const landed = shippedNewer()
  const gateway = shippedNewer({
    installed: landed.installed,
    catalogue: landed.catalogue,
    update: vi.fn(async (pkg, requestId) => {
      await landed.update(pkg, requestId)
      throw new Error("closed")
    }),
  })
  await drawCatalogue(gateway)
  await open("app:student-workspace")
  await act(async () => updateButton()?.click())
  await settle()
  await settle()
  expect(updateButton()).toBeNull()
  expect(refusals()).toHaveLength(1)
})
