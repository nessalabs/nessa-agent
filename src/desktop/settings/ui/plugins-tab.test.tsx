// @vitest-environment jsdom
import { act, useState } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, expect, it } from "vitest"
import type { InstalledApp } from "@nessa/client"
import {
  InstalledAppsContext,
  type InstalledAppsContextValue,
} from "../../installed-apps/ui/installed-apps-context"
import type { InstalledAppsGateway } from "../../installed-apps/adapters/installed-apps-gateway"
import type { McpServersGateway } from "../adapters/mcp-servers-gateway"
import type { NativeHooksGateway } from "../adapters/native-hooks-gateway"
import type { SettingsTabId } from "../model/settings-catalogue"
import { PluginsTab } from "./plugins-tab"
import { SettingsOpenTab } from "./settings-controls"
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
    follow: () => () => {},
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

const hooks: NativeHooksGateway = {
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

function Harness({
  mcp,
  opened,
}: {
  mcp: McpServersGateway | undefined
  opened: SettingsTabId[]
}) {
  const [list, setList] = useState<readonly InstalledApp[]>([student, butler])
  setApps = setList
  return (
    <InstalledAppsContext.Provider value={apps(list)}>
      <McpServersProvider gateway={mcp}>
        <NativeHooksProvider gateway={hooks}>
          <SettingsOpenTab.Provider value={(tab) => opened.push(tab)}>
            <PluginsTab />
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

const open = async (id: string) =>
  act(async () =>
    host
      .querySelector<HTMLButtonElement>(`[data-plugin="${id}"] .settings-plugin-open`)
      ?.click(),
  )

it("[PLUGIN-017|test|lists-every-owner] lists each installed app, server and agent's hooks through its owner", async () => {
  await act(async () => root.render(<Harness mcp={listed} opened={[]} />))
  expect(cards()).toEqual([
    ["hooks:claude", "Hooks · Allowed"],
    ["hooks:codex", "Hooks · Off"],
    ["mcpServer:name:github", "MCP server · On"],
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
    "Couldn’t read MCP servers.",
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
  expect(page?.querySelector(".settings-plugin-title")?.textContent).toBe("Repo butler")
  expect(page?.textContent).toContain("By butler.example.com")
  expect(page?.querySelector(".settings-plugin-parts-heading")?.textContent).toBe("Apps1")
  expect(page?.textContent).toContain("Version 0.1.0")
  const owner = page?.querySelector<HTMLButtonElement>("[data-plugin-owner]")
  expect(owner?.getAttribute("aria-label")).toBe("Open Workspace › Apps")
  await act(async () => owner?.click())
  expect(opened).toEqual(["installed-apps"])
  await act(async () =>
    host.querySelector<HTMLButtonElement>("[data-plugin-back]")?.click(),
  )
  expect(host.querySelector("[data-plugin-page]")).toBeNull()
})

it("[PLUGIN-017|test|page-follows-the-listing] goes back to the list when the open card's app is uninstalled", async () => {
  await act(async () => root.render(<Harness mcp={listed} opened={[]} />))
  await open("app:student-workspace")
  expect(host.querySelector("[data-plugin-page]")).not.toBeNull()
  await act(async () => setApps([butler]))
  expect(host.querySelector("[data-plugin-page]")).toBeNull()
  expect(cards().map(([id]) => id)).not.toContain("app:student-workspace")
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
