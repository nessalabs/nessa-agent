// @vitest-environment jsdom
import { pickedCommands } from "../../installed-apps/adapters/picked-commands"
import { act, useContext, useLayoutEffect, useState } from "react"
import { renderToStaticMarkup } from "react-dom/server"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, expect, it, vi } from "vitest"
import {
  NessaRpcError,
  type AppCatalogueEntry,
  type AppsIssueCredentialResult,
  type CheckedAppPackage,
  type InstalledApp,
} from "@nessa/client"
import {
  InstalledAppsContext,
  InstalledAppsProvider,
  type InstalledAppsContextValue,
} from "../../installed-apps/ui/installed-apps-context"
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
} from "./settings-controls"
import { McpServersProvider, NativeHooksProvider } from "./settings-wiring"
import { wholeAppView } from "../../installed-apps/model/app-views"

const hostWindow = vi.hoisted(() => ({
  acceptAppSetup: vi.fn(async (..._args: unknown[]) => undefined),
  installedAppGrants: vi.fn(async (_appId: string) => ({
    requested: [] as string[],
    granted: [] as string[],
  })),
  handInstalledAppCredential: vi.fn(async (..._args: unknown[]) => undefined),
  placeInstalledApp: vi.fn(async (..._args: unknown[]) => undefined),
}))
vi.mock("../../../host", async (original) => ({
  ...(await original<typeof import("../../../host")>()),
  ...hostWindow,
}))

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
  views: [],
  commands: [],
} as InstalledApp

const butler = {
  appId: "repo-butler",
  packageVersion: "0.1.0",
  digest: "b".repeat(64),
  source: "butler.example.com",
  setup: { step: "row", trust: "local" },
  views: [],
  commands: [],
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

const emptyCatalogue = {
  catalogue: async () => [],
  permissions: async () => ({ requested: [], turnedOff: [] }),
} as Partial<InstalledAppsGateway> as InstalledAppsGateway

function apps(list: readonly InstalledApp[]): InstalledAppsContextValue {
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
    markChanged: () => {},
    setMounted: async () => undefined,
    setUp: async () => false,
    update: async () => false,
    showSheetIn: () => {},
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
        <NativeHooksProvider gateway={hooks} cookieHelpers={helpers}>
          <SettingsOpenTab.Provider value={(tab) => opened.push(tab)}>
            <SettingsOwnHeader.Provider value={(own) => owned.push(own)}>
              <SettingsPageChosen.Provider value={chosen}>
                <PluginsTab />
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

const studentEntry: AppCatalogueEntry = {
  appId: "student-workspace",
  name: "Student workspace",
  packageVersion: "0.1.0",
  digest: "d".repeat(64),
  description: "Courses and deadlines in one place.",
  trust: "nessa",
  requestedCapabilities: ["workspace.change"],
  desktop: [],
}

const labEntry: AppCatalogueEntry = {
  appId: "lab-notes",
  name: "lab-notes",
  packageVersion: "0.4.2",
  digest: "e".repeat(64),
  trust: "team",
  requestedCapabilities: ["chats.read"],
  desktop: [],
}

const packageOf = (entry: AppCatalogueEntry): CheckedAppPackage => ({
  package: {
    manifest: btoa(entry.appId),
    assets: [{ path: "index.html", bytes: btoa(entry.name) }],
  },
  review: {
    appId: entry.appId,
    packageVersion: entry.packageVersion,
    entrypoint: "index.html",
    assetCount: 1,
    digest: entry.digest,
    requestedCapabilities: entry.requestedCapabilities,
    desktop: entry.desktop,
    views: [wholeAppView],
    trust: entry.trust,
  },
})

function offering(
  entries: readonly AppCatalogueEntry[],
  overrides: Partial<InstalledAppsGateway> = {},
) {
  const installed = new Map<string, InstalledApp>()
  const gateway = {
    installed: vi.fn(async () => [...installed.values()]),
    catalogue: vi.fn(async () => entries.filter((each) => !installed.has(each.appId))),
    catalogueRead: vi.fn(async (appId: string, digest: string) => {
      const entry = entries.find(
        (each) => each.appId === appId && each.digest === digest && !installed.has(appId),
      )
      if (!entry) throw new NessaRpcError("app_not_installed", "not offered", undefined)
      return packageOf(entry)
    }),
    install: vi.fn(async (pkg: CheckedAppPackage["package"], digest: string) => {
      const entry = entries.find((each) => each.digest === digest)
      if (!entry || pkg.manifest !== btoa(entry.appId))
        throw new NessaRpcError("app_review_stale", "stale", undefined)
      const app = {
        appId: entry.appId,
        packageVersion: entry.packageVersion,
        digest,
        setup: { step: "live", trust: entry.trust },
        views: [],
        commands: [],
      } as InstalledApp
      installed.set(entry.appId, app)
      return app
    }),
    permissions: async () => ({ requested: [], turnedOff: [] }),
    ...overrides,
  }
  return gateway as typeof gateway & InstalledAppsGateway
}

function Catalogued({
  gateway,
  installable = true,
}: {
  gateway: InstalledAppsGateway | undefined
  installable?: boolean
}) {
  return (
    <InstalledAppsProvider
      gateway={gateway}
      installable={installable}
      requestId={() => "r"}
    >
      <PluginsTab />
      <Probe />
    </InstalledAppsProvider>
  )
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

const addButton = (id?: string) =>
  host.querySelector<HTMLButtonElement>(
    id === undefined
      ? "[data-plugin-page] [data-plugin-add]"
      : `[data-plugin="${id}"] [data-plugin-add]`,
  )

const settle = () =>
  act(async () => {
    await new Promise((resolve) => setTimeout(resolve, 0))
  })

const sheet = () => document.querySelector<HTMLElement>("[data-setup-sheet]")

async function pressAdd(id?: string) {
  await act(async () => addButton(id)?.click())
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

it("[PLUGIN-018|test|add-through-setup-sheet] lists what could be added under who vouches for it, with + only there", async () => {
  await drawCatalogue(offering([studentEntry, labEntry]))
  expect(
    [...host.querySelectorAll(".settings-plugins-heading")].map(
      (each) => each.textContent,
    ),
  ).toEqual(["Installed", "Made by Nessa", "From your team"])
  expect(section("nessa")).toEqual([studentId])
  expect(section("team")).toEqual([labId])
  expect(addButton(studentId)?.getAttribute("aria-label")).toBe("Add Student workspace")
  expect(addButton(labId)?.getAttribute("aria-label")).toBe("Add Lab notes")
  expect(host.querySelector("[data-plugin-more]")).toBeNull()
})

it("[PLUGIN-018|test|add-through-setup-sheet] opens the setup sheet with the trust tag, and Cancel sends nothing and gives + its focus back", async () => {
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
  expect(document.activeElement).toBe(addButton(studentId))
  await pressAdd(labId)
  expect(sheet()?.querySelector("[data-setup-trust]")?.textContent).toBe(
    "Approved by your team",
  )
  await answer("cancel")
  expect(section("team")).toEqual([labId])
})

it("[PLUGIN-018|test|add-through-setup-sheet] installs the reviewed bytes, moves the card to Installed and focuses it there", async () => {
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
  expect(installedCards()).toEqual([])
  expect(document.activeElement).toBe(field)
})

it("[PLUGIN-018|test|add-through-setup-sheet] has Add on the page of a plugin not installed, and the page becomes the installed app's", async () => {
  await drawCatalogue(offering([studentEntry, labEntry]))
  await open(studentId)
  const page = () => host.querySelector("[data-plugin-page]")
  expect(page()?.querySelector("[data-plugin-owner]")).toBeNull()
  expect(page()?.textContent).toContain("Courses and deadlines in one place.")
  expect(page()?.textContent).toContain("Open chats in Nessa’s window")
  await pressAdd()
  await answer("cancel")
  expect(document.activeElement).toBe(addButton())
  await pressAdd()
  await answer("accept")
  await settle()
  expect(page()?.getAttribute("data-plugin-page")).toBe("app:student-workspace")
  expect(addButton()).toBeNull()
  expect(page()?.querySelector("[data-plugin-owner]")).not.toBeNull()
  expect(page()?.textContent).toContain("By Nessa")
  expect(document.activeElement).toBe(page()?.querySelector("#settings-heading"))
  await act(async () => back())
  expect(document.activeElement).toBe(openButton("app:student-workspace"))
})

it("[PLUGIN-018|test|catalogue-unread-said] says a refused or unanswered catalogue in its own sentence", async () => {
  const refusing = (cause: unknown) =>
    offering([], { catalogue: () => Promise.reject(cause) })
  const said = () => host.querySelector('[data-plugins-catalogue="unread"]')?.textContent
  await drawCatalogue(refusing(new NessaRpcError("forbidden", "no", undefined)))
  expect(said()).toBe("Only an administrator can see the plugins you could add.")
  await drawCatalogue(refusing(new NessaRpcError("apps_not_configured", "", undefined)))
  expect(said()).toBe("This gateway can’t list plugins to add right now.")
  await drawCatalogue(refusing(new Error("closed")))
  expect(said()).toBe("Couldn’t read the plugins you could add.")
  await drawCatalogue(offering([], { catalogue: pending }))
  expect(host.querySelector('[data-plugins-catalogue="reading"]')).not.toBeNull()
  await drawCatalogue(undefined)
  expect(host.querySelector("[data-plugins-catalogue]")).toBeNull()
})

it("[PLUGIN-018|test|catalogue-unread-said] draws nothing of a replaced gateway, even when it answers late", async () => {
  const late = held<readonly AppCatalogueEntry[]>()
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
  await act(async () => addButton(labId)?.click())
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
  await act(async () => addButton(studentId)?.click())
  const second = offering([studentEntry])
  await drawCatalogue(second)
  await act(async () => reading.answer(packageOf(studentEntry)))
  await settle()
  expect(sheet()).toBeNull()
  expect(second.install).not.toHaveBeenCalled()
})

it("[PLUGIN-018|test|add-through-setup-sheet] offers no + in a window that cannot install apps, and says where to", async () => {
  await drawCatalogue(offering([studentEntry]), false)
  expect(section("nessa")).toEqual([studentId])
  expect(addButton(studentId)).toBeNull()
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
  await act(async () => addButton(studentId)?.click())
  const second = offering([studentEntry])
  await drawCatalogue(second)
  await settle()
  const installed = vi.mocked(second.installed)
  const asked = installed.mock.calls.length
  await act(async () => reading.refuse(new NessaRpcError("app_blocked", "", undefined)))
  await settle()
  expect(refusals()).toEqual([])
  expect(installed).toHaveBeenCalledTimes(asked)
})

it("[PLUGIN-018|test|add-through-setup-sheet] drops a refusal shown for a gateway once it is replaced", async () => {
  const refusing = offering([studentEntry], {
    catalogueRead: () => Promise.reject(new NessaRpcError("app_blocked", "", undefined)),
  })
  await drawCatalogue(refusing)
  await act(async () => addButton(studentId)?.click())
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
  await act(async () => addButton(studentId)?.click())
  expect(addButton(studentId)?.getAttribute("aria-busy")).toBe("true")
  await drawCatalogue(offering([studentEntry, labEntry]))
  await settle()
  expect(addButton(studentId)?.hasAttribute("aria-busy")).toBe(false)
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
  await act(async () => addButton(studentId)?.click())
  expect(openButton(studentId)?.textContent).toContain("Adding…")
  expect(addButton(studentId)?.querySelector(".desktop-working")).not.toBeNull()
  expect(openButton(labId)?.textContent).not.toContain("Adding…")
  await open(studentId)
  expect(addButton()?.textContent).toBe("Adding…")
})

it("[PLUGIN-018|test|add-through-setup-sheet] says a refused add by the card or the page it was pressed on", async () => {
  await drawCatalogue(
    offering([studentEntry, labEntry], {
      catalogueRead: () =>
        Promise.reject(new NessaRpcError("app_blocked", "", undefined)),
    }),
  )
  await act(async () => addButton(labId)?.click())
  await settle()
  expect(refusals()).toEqual(["Your team blocked Lab notes, so it can’t be added."])
  expect(
    host.querySelector(`[data-plugin="${labId}"] [data-plugins-refused]`),
  ).not.toBeNull()
  await open(labId)
  expect(refusals()).toEqual([])
  await act(async () => addButton()?.click())
  await settle()
  expect(refusals()).toEqual(["Your team blocked Lab notes, so it can’t be added."])
})

it("[PLUGIN-018|test|catalogue-leaves-out-installed] says nothing against a plugin another window installed first", async () => {
  const gateway = offering([studentEntry, labEntry])
  await drawCatalogue(gateway)
  await gateway.install(packageOf(labEntry).package, labEntry.digest, "other", {
    turnedOff: [],
    mountedSidebar: false,
  })
  await act(async () => addButton(labId)?.click())
  await settle()
  await settle()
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
  expect(installedCards()).toEqual(["app:student-workspace"])
  expect(
    host.querySelector('[data-plugin="app:student-workspace"] [data-plugins-refused]')
      ?.textContent,
  ).toBe(
    "Student workspace is installed, but this computer couldn’t finish setting it up. Open it from Settings › Workspace › Apps to try again.",
  )
  expect(refusals()).toHaveLength(1)
})

function permitting(
  permissions: InstalledAppsGateway["permissions"],
  setPermission: InstalledAppsGateway["setPermission"] = pending,
) {
  return {
    installed: async () => [student],
    catalogue: async () => [],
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
  "chats.read",
  "chats.change",
  "issues.read",
  "issues.change",
  "artifacts.change",
  "records.change",
  "workspace.change",
] as const

it("[PLUGIN-019|test|critical-never-folded] draws each permission on its own, critical ones on cards of their own", async () => {
  await openStudent(
    permitting(async () => ({
      requested: [...everyNormalAsk, "issues.read.everywhere", "chats.change.everywhere"],
      turnedOff: ["chats.change.everywhere", "chats.change"],
    })),
  )
  expect(everyNormalAsk.map(isOn)).toEqual(
    everyNormalAsk.map((n) => String(n !== "chats.change")),
  )
  expect([isOn("issues.read.everywhere"), isOn("chats.change.everywhere")]).toEqual([
    "true",
    "false",
  ])
  for (const name of ["issues.read.everywhere", "chats.change.everywhere"]) {
    const card = permission(name)?.closest('[data-tone="critical"]')
    expect(card?.querySelectorAll("[data-app-permission]")).toHaveLength(1)
  }
  expect(permission("chats.read")?.closest('[data-tone="critical"]')).toBeNull()
  const page = host.querySelector('[data-app-permissions="read"]')
  expect(page?.firstElementChild?.textContent).toContain(
    "out and stops the chats it is running",
  )
})

it("[PLUGIN-019|test|one-change-at-a-time] waits for the gateway's answer and sends no second change", async () => {
  let answer: (off: ["chats.change"]) => void = () => {}
  let off: readonly "chats.change"[] = []
  const gateway = permitting(
    async () => ({ requested: ["chats.read", "chats.change"], turnedOff: [...off] }),
    () => new Promise((resolve) => (answer = resolve)),
  )
  await openStudent(gateway)
  switchOf("chats.change")?.focus()
  await press("chats.change")
  await press("chats.change")
  await press("chats.read")
  expect(gateway.setPermission).toHaveBeenCalledExactlyOnceWith(
    "student-workspace",
    "chats.change",
    false,
    "r",
  )
  expect(isOn("chats.change")).toBe("true")
  expect(permission("chats.change")?.getAttribute("aria-busy")).toBe("true")
  expect(permission("chats.read")?.getAttribute("aria-busy")).toBeNull()
  expect(switchOf("chats.read")?.getAttribute("aria-disabled")).toBe("true")
  off = ["chats.change"]
  await act(async () => answer(["chats.change"]))
  expect(isOn("chats.change")).toBe("false")
  expect(permission("chats.change")?.getAttribute("aria-busy")).toBeNull()
  expect(document.activeElement).toBe(switchOf("chats.change"))
  expect(gateway.permissions).toHaveBeenCalledTimes(2)
})

it("[PLUGIN-019|test|failed-change-keeps-the-answer] says a change failed and shows what the gateway holds", async () => {
  await openStudent(
    permitting(
      async () => ({ requested: ["chats.change"], turnedOff: [] }),
      async () => {
        throw new NessaRpcError("apps_audit_unavailable", "no", undefined)
      },
    ),
  )
  await press("chats.change")
  expect(isOn("chats.change")).toBe("true")
  expect(permission("chats.change")?.querySelector('[role="alert"]')?.textContent).toBe(
    "That didn’t finish, and it may be signed out. Try again.",
  )
})

it("[PLUGIN-019|test|failed-change-keeps-the-answer] still says so when it cannot read them again", async () => {
  let gone = false
  const refuse = async () => {
    if (gone) throw new Error("gone")
    return { requested: ["chats.change" as const], turnedOff: [] }
  }
  await openStudent(
    permitting(refuse, async () => {
      gone = true
      throw new Error("gone")
    }),
  )
  await press("chats.change")
  expect(isOn("chats.change")).toBe("true")
  expect(permission("chats.change")?.querySelector('[role="alert"]')).not.toBeNull()
})

it("[PLUGIN-019|test|off-ends-its-reach] replaces the sign-in this computer keeps for a plugin's own program, and says when it could not", async () => {
  hostWindow.installedAppGrants.mockResolvedValue({
    requested: ["localCode"],
    granted: ["localCode"],
  })
  let off: "chats.change"[] = []
  const gateway = {
    ...permitting(
      async () => ({ requested: ["chats.read", "chats.change"], turnedOff: [...off] }),
      async () => (off = ["chats.change"]),
    ),
    read: async () =>
      ({
        package: {},
        review: {
          digest: student.digest,
          server: {},
          requestedCapabilities: ["chats.read", "chats.change"],
        },
      }) as unknown as CheckedAppPackage,
    issueCredential: vi.fn(
      async () => ({ credential: "newer", expiresAt: 1 }) as AppsIssueCredentialResult,
    ),
  } as Partial<InstalledAppsGateway> as InstalledAppsGateway
  await openStudent(gateway)
  hostWindow.handInstalledAppCredential
    .mockClear()
    .mockRejectedValueOnce(new Error("disk"))
  await press("chats.change")
  expect(isOn("chats.change")).toBe("false")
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
    async () => ({ requested: ["chats.change"], turnedOff: [] }),
    async () => {
      throw new NessaRpcError("app_permission_not_requested", "not asked for")
    },
  )
  await openStudent(gateway)
  hostWindow.installedAppGrants.mockClear()
  await press("chats.change")
  expect(permission("chats.change")?.querySelector('[role="alert"]')).not.toBeNull()
  expect(hostWindow.installedAppGrants).not.toHaveBeenCalled()
})

it("[PLUGIN-019|test|off-ends-its-reach] asks a new gateway for no sign-in when a change made on the one before it is answered late", async () => {
  const late = held<readonly "chats.change"[]>()
  const read = async () => ({ requested: ["chats.change" as const], turnedOff: [] })
  await openStudent(permitting(read, late.promise))
  await press("chats.change")
  const second = permitting(read)
  await drawCatalogue(second)
  await settle()
  const asked = vi.mocked(second.permissions).mock.calls.length
  hostWindow.installedAppGrants.mockClear()
  await act(async () => late.answer(["chats.change"]))
  await settle()
  expect(hostWindow.installedAppGrants).not.toHaveBeenCalled()
  expect(second.permissions).toHaveBeenCalledTimes(asked)
  expect(isOn("chats.change")).toBe("true")
})

it("[PLUGIN-019|test|unread-is-not-off] says it could not read them, and reads again when asked", async () => {
  let fails = true
  await openStudent(
    permitting(async () => {
      if (fails) throw new Error("gone")
      return { requested: ["chats.change"], turnedOff: [] }
    }),
  )
  const unread = host.querySelector('[data-app-permissions="unread"]')
  expect(unread?.textContent).toContain("Couldn’t read these")
  expect(host.querySelector('[role="switch"]')).toBeNull()
  fails = false
  const again = unread?.querySelector("button")
  again?.focus()
  await act(async () => again?.click())
  expect(isOn("chats.change")).toBe("true")
  expect(document.activeElement).toBe(host.querySelector("[data-app-permissions]"))
})

it("[PLUGIN-019|test|asked-for-nothing] says so for a plugin that asked for nothing", async () => {
  await openStudent(permitting(async () => ({ requested: [], turnedOff: [] })))
  expect(host.querySelector('[data-app-permissions="none"]')?.textContent).toContain(
    "asks for nothing in Nessa.",
  )
  expect(host.querySelector('[role="switch"]')).toBeNull()
})

function shippedNewer(overrides: Partial<InstalledAppsGateway> = {}) {
  let held = {
    appId: "student-workspace",
    packageVersion: "0.0.9",
    digest: "c".repeat(64),
    setup: { step: "live", trust: "nessa" },
    views: [],
    commands: [],
  } as InstalledApp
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
  expect(card()?.textContent).toContain("Ready")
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
