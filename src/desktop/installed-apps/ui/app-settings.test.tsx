// @vitest-environment jsdom
import * as React from "react"
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, expect, it, vi } from "vitest"
import { ClockProvider } from "../../../clock"
import {
  NessaRpcError,
  type PluginRight,
  type PluginServerRuntime,
  type CheckedAppPackage,
  type InstalledPlugin,
} from "@nessa/client/internal"
import type { AppUpdate, AppUpdateApproval } from "../adapters/app-update"
import {
  AppNotPlacedError,
  type InstalledAppsGateway,
} from "../adapters/installed-apps-gateway"
import { InstalledAppsContext, InstalledAppsProvider } from "./installed-apps-context"
import { AppRunButton, AppSettings, AppStanding } from "./app-settings"
import { useAppCatalogue } from "./use-app-catalogue"
import { useAppChanges } from "./use-app-changes"
import { Provider } from "react-redux"
import { configureStore } from "@reduxjs/toolkit"
import { createToasts, ToastsProvider } from "../../toasts"
import { AppPermissions } from "./app-permissions"
import { MountedAppMenu } from "./mounted-app-menu"
import { useInstallPage } from "./use-install-page"
import { wholeAppView } from "../model/app-views"
import { desktopEventBus } from "../../adapters/desktop-event-bus"

const DIGEST = "a".repeat(64)

const host = vi.hoisted(() => ({
  canInstallApps: vi.fn(() => true),
  acceptAppSetup: vi.fn(async (..._args: unknown[]) => undefined),
  openInstalledApp: vi.fn(async (..._args: unknown[]) => undefined),
  placeInstalledApp: vi.fn(async (..._args: unknown[]) => undefined),
  removeInstalledApp: vi.fn(async (_appId: string) => undefined),
  keepOnlyInstalledApps: vi.fn(async (_appIds: readonly string[]) => [] as string[]),
  stopInstalledApp: vi.fn(async (_appId: string) => undefined),
  runningInstalledApps: vi.fn(async () => [] as string[]),
  onInstalledAppsChanged: vi.fn(async (_handler: () => void) => () => undefined),
  handInstalledAppCredential: vi.fn(async (..._args: unknown[]) => undefined),
  installedAppGrants: vi.fn(async (_appId: string) => ({
    requested: [] as string[],
    granted: [] as string[],
  })),
  setInstalledAppGrant: vi.fn(async (_appId: string, request: string, on: boolean) => ({
    requested: ["notifications", "tray"],
    granted: on ? [request] : [],
  })),
}))
vi.mock("../../../host", () => host)

;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true

let container: HTMLDivElement
let setUpAnswer = false
const sheetsShown: string[] = []
let root: Root

beforeEach(() => {
  container = document.createElement("div")
  document.body.append(container)
  root = createRoot(container)
  host.acceptAppSetup.mockReset().mockResolvedValue(undefined)
  setUpAnswer = false
  sheetsShown.length = 0
  updating.onCheck = false
  updating.turnedOff = []
  updating.review = {}
  host.openInstalledApp.mockReset().mockResolvedValue(undefined)
  host.placeInstalledApp.mockReset().mockResolvedValue(undefined)
  host.removeInstalledApp.mockReset().mockResolvedValue(undefined)
  host.keepOnlyInstalledApps.mockReset().mockResolvedValue([])
  host.stopInstalledApp.mockReset().mockResolvedValue(undefined)
  host.runningInstalledApps.mockReset().mockResolvedValue([])
  host.handInstalledAppCredential.mockReset().mockResolvedValue(undefined)
  host.installedAppGrants
    .mockReset()
    .mockResolvedValue({ requested: [], granted: ["localCode"] })
  host.setInstalledAppGrant.mockClear()
})

afterEach(() => {
  act(() => root.unmount())
  container.remove()
})

function checked(
  appId: string,
  packageVersion: string,
  server?: PluginServerRuntime,
): CheckedAppPackage {
  return {
    package: {
      manifest: btoa(`${appId}@${packageVersion}`),
      assets: [{ path: "index.html", bytes: btoa("<h1>hi</h1>") }],
    },
    review: {
      pluginId: appId,
      packageVersion,
      entrypoint: "index.html",
      assetCount: 1,
      digest: "a".repeat(64),
      requestedCapabilities: server ? ["sessions.read", "sessions.change"] : [],
      desktop: [],
      views: server ? [] : [wholeAppView],
      trust: "local",
      tools: [],
      ...(server ? { server: { entry: "server/main.mjs", runtime: server } } : {}),
    },
  }
}

const updating: {
  onCheck: boolean
  turnedOff: PluginRight[]
  review: Partial<CheckedAppPackage["review"]>
} = { onCheck: false, turnedOff: [], review: {} }

function keeping() {
  const installed = new Map<string, InstalledPlugin>()
  const servers = new Map<string, PluginServerRuntime>()
  const gateway = {
    pageStarter: vi.fn(async (appId: string, version: string) => checked(appId, version)),
    review: vi.fn(async () => checked("x", "1").review),
    install: vi.fn(async (pkg: CheckedAppPackage["package"], digest: string) => {
      void pkg
      expect(digest).toBe("a".repeat(64))
      const app: InstalledPlugin = {
        pluginId: "notes",
        packageVersion: "1.0.0",
        digest: DIGEST,
        views: [wholeAppView],
        commands: [],
      }
      installed.set(app.pluginId, app)
      return app
    }),
    update: vi.fn(
      async (
        _pkg: CheckedAppPackage["package"],
        _requestId: string,
        approval?: AppUpdateApproval,
      ): Promise<AppUpdate> => {
        const review = { ...checked("notes", "1.1.0").review, ...updating.review }
        const app = {
          pluginId: "notes",
          packageVersion: "1.1.0",
          digest: review.digest,
          views: [wholeAppView],
          commands: [],
        }
        if (approval === undefined && !updating.onCheck)
          return { kind: "asked", review, turnedOff: updating.turnedOff, added: [] }
        installed.set(app.pluginId, app)
        return { kind: "updated", app, review }
      },
    ),
    installed: vi.fn(async () => [...installed.values()]),
    read: vi.fn(async (appId: string) => checked(appId, "1.0.0", servers.get(appId))),
    uninstall: vi.fn(async (appId: string) => {
      installed.delete(appId)
    }),
    catalogue: vi.fn(async () => []),
    catalogueRead: vi.fn(async (appId: string, _digest: string) =>
      checked(appId, "1.0.0", servers.get(appId)),
    ),
    setMounted: vi.fn(async (appId: string, sidebar: boolean) => {
      const current = installed.get(appId) ?? {
        pluginId: appId,
        packageVersion: "1.0.0",
        digest: DIGEST,
        views: [wholeAppView],
        commands: [],
      }
      const updated = { ...current, mountedSidebar: sidebar }
      installed.set(appId, updated)
      return updated
    }),
    permissions: vi.fn(async () => ({ requested: [], turnedOff: [] })),
    setPermission: vi.fn(async () => [] as PluginRight[]),
    issueCredential: vi.fn(async (appId: string, requestId: string) => ({
      requestId,
      pluginId: appId,
      credentialId: `credential-${appId}`,
      credential: `secret-for-${appId}`,
      capabilities: ["sessions.read", "sessions.change"] as PluginRight[],
      expiresAtSeconds: 1,
    })),
    revokeCredentials: vi.fn(async () => 1),
    stop: vi.fn(async (appId: string) => {
      const app = installed.get(appId)
      if (!app) return 0
      const stopped = app.running ?? 0
      installed.set(appId, { ...app, running: 0 })
      return stopped
    }),
  } satisfies InstalledAppsGateway
  return Object.assign(gateway, { installed_: installed, servers_: servers })
}

async function settle() {
  for (let i = 0; i < 5; i++) await act(async () => await Promise.resolve())
}

let add: ReturnType<typeof useAppCatalogue>["add"]

function Apps() {
  const { listing } = React.useContext(InstalledAppsContext)
  const changes = useAppChanges()
  const catalogue = useAppCatalogue()
  add = catalogue.add
  const { refused } = changes.state
  return (
    <>
      {listing.kind === "ready"
        ? listing.apps.map((app) => (
            <section key={app.pluginId} data-app-page={app.pluginId}>
              <AppStanding app={app} />
              <AppRunButton app={app} changes={changes} />
              <AppSettings app={app} name={app.pluginId} changes={changes} />
            </section>
          ))
        : null}
      {refused ? <p data-refused={refused.appId}>{refused.words}</p> : null}
    </>
  )
}

async function addNotes(
  gateway: ReturnType<typeof keeping>,
  server?: PluginServerRuntime,
) {
  if (server) gateway.servers_.set("notes", server)
  if (!add) throw new Error("this window cannot add apps")
  act(() => void add?.({ appId: "notes", digest: DIGEST, name: "Notes" }))
  await answerSheets()
}

const standing = (appId: string) =>
  container.querySelector(`[data-installed-app-standing="${appId}"]`)?.textContent ?? ""

async function uninstall(appId: string) {
  act(() =>
    container
      .querySelector<HTMLButtonElement>(`[data-installed-app-uninstall="${appId}"]`)
      ?.click(),
  )
  act(() =>
    document.querySelector<HTMLButtonElement>("[data-uninstall-confirm]")?.click(),
  )
  await settle()
}

function draw(gateway: InstalledAppsGateway) {
  act(() =>
    root.render(
      <ClockProvider now={() => 1000} elapsed={() => 1000}>
        <InstalledAppsProvider gateway={gateway} requestId={() => "req"}>
          <Apps />
        </InstalledAppsProvider>
      </ClockProvider>,
    ),
  )
}

async function answerSheets() {
  await settle()
  const sheet = document.querySelector("[data-setup-sheet]")
  if (!sheet) return
  sheetsShown.push(sheet.getAttribute("data-setup-sheet") ?? "")
  const answer = document.querySelector<HTMLButtonElement>(
    setUpAnswer ? "[data-setup-accept]" : "[data-setup-cancel]",
  )
  if (!answer) throw new Error("the setup sheet has no answer")
  act(() => answer.click())
  await settle()
}

async function press(selector: string) {
  const button = container.querySelector<HTMLButtonElement>(selector)
  if (!button) throw new Error(`no button ${selector}`)
  act(() => button.click())
  await answerSheets()
}

it("[PLUGIN-004|unit|cancel-keeps-nothing] installs nothing when the person cancels the setup sheet", async () => {
  const gateway = keeping()
  draw(gateway)
  await settle()
  await addNotes(gateway)
  expect(sheetsShown).toEqual(["notes"])
  expect(host.acceptAppSetup).not.toHaveBeenCalled()
  expect(gateway.install).not.toHaveBeenCalled()
  expect(host.placeInstalledApp).not.toHaveBeenCalled()
  expect(container.querySelector("[data-installed-app]")).toBeNull()
  expect(container.querySelector("iframe")).toBeNull()
})

it("installs the reviewed digest on Yes, then opens, stops and uninstalls it", async () => {
  const gateway = keeping()
  setUpAnswer = true
  draw(gateway)
  await settle()
  await addNotes(gateway)
  expect(gateway.install).toHaveBeenCalledTimes(1)
  expect(host.acceptAppSetup).toHaveBeenCalledWith(
    expect.objectContaining({ pluginId: "notes", digest: "a".repeat(64) }),
    checked("notes", "1.0.0").package,
    expect.anything(),
  )
  expect(gateway.install.mock.invocationCallOrder[0]).toBeLessThan(
    host.acceptAppSetup.mock.invocationCallOrder[0] ?? 0,
  )
  expect(container.querySelector('[data-installed-app="notes"]')).not.toBeNull()

  await press('[data-installed-app-open="notes"]')
  expect(host.openInstalledApp).toHaveBeenCalledWith(
    "notes",
    checked("notes", "1.0.0").package,
    "a".repeat(64),
  )

  await uninstall("notes")
  expect(host.stopInstalledApp).toHaveBeenCalledWith("notes")
  expect(gateway.uninstall).toHaveBeenCalledWith("notes", "req")
  expect(host.removeInstalledApp).toHaveBeenCalledWith("notes")
  expect(host.stopInstalledApp.mock.invocationCallOrder.at(-1)).toBeLessThan(
    host.removeInstalledApp.mock.invocationCallOrder[0] ?? 0,
  )
  expect(container.querySelector('[data-installed-app="notes"]')).toBeNull()
})

const homeView = { ...wholeAppView, places: ["sidebar" as const, "pane" as const] }

it("[INSTAPP-003|test|home-app-opens-in-nessa] sets up an app with a sidebar page without a launcher, and opens it in the window", async () => {
  const gateway = keeping()
  const read = checked("notes", "1.0.0")
  gateway.catalogueRead.mockResolvedValue({
    ...read,
    review: { ...read.review, views: [homeView] },
  })
  gateway.install.mockImplementation(async () => {
    const app: InstalledPlugin = {
      pluginId: "notes",
      packageVersion: "1.0.0",
      digest: DIGEST,
      views: [homeView],
      commands: [],
      running: 1,
    }
    gateway.installed_.set(app.pluginId, app)
    return app
  })
  const shown: string[] = []
  const stops = [
    desktopEventBus.on("show-workspace", () => shown.push("workspace")),
    desktopEventBus.on("open-app", (appId) => shown.push(appId)),
  ]
  setUpAnswer = true
  draw(gateway)
  await settle()
  await addNotes(gateway)
  expect(container.querySelector('[data-installed-app="notes"]')).not.toBeNull()
  expect(host.acceptAppSetup).not.toHaveBeenCalled()
  expect(container.querySelector('[data-installed-app-stop="notes"]')).not.toBeNull()
  await press('[data-installed-app-open="notes"]')
  stops.forEach((stop) => stop())
  expect(gateway.setMounted).toHaveBeenCalledWith("notes", true, "req")
  expect(shown).toEqual(["workspace", "notes"])
  expect(host.placeInstalledApp).not.toHaveBeenCalled()
  expect(host.openInstalledApp).not.toHaveBeenCalled()
})

it("[INSTAPP-003|test|home-app-opens-in-nessa] takes away the launcher of an app that opens in Nessa, unless it asks for something on the computer", async () => {
  const gateway = keeping()
  for (const pluginId of ["notes", "home", "bell", "quiet", "unread"])
    gateway.installed_.set(pluginId, {
      pluginId,
      packageVersion: "1.0.0",
      digest: DIGEST,
      views: [pluginId === "notes" ? wholeAppView : homeView],
      commands: [],
    })
  host.installedAppGrants.mockImplementation(async (appId) => ({
    requested: appId === "home" ? [] : ["notifications"],
    granted: [],
  }))
  gateway.read.mockImplementation(async (appId) => {
    if (appId === "unread") throw new Error("not now")
    const read = checked(appId, "2.0.0")
    return {
      ...read,
      review: { ...read.review, desktop: appId === "bell" ? ["notifications"] : [] },
    }
  })
  draw(gateway)
  await settle()
  expect(host.keepOnlyInstalledApps).toHaveBeenLastCalledWith(["notes", "bell", "unread"])
})

it("keeps only the launchers of apps the gateway lists after each read", async () => {
  const gateway = keeping()
  await gateway.install(checked("notes", "1.0.0").package, "a".repeat(64))
  draw(gateway)
  await settle()
  expect(host.keepOnlyInstalledApps).toHaveBeenLastCalledWith(["notes"])

  await uninstall("notes")
  expect(host.keepOnlyInstalledApps).toHaveBeenLastCalledWith([])
})

it("hands a new app with a server its credential, and only that app", async () => {
  const gateway = keeping()
  setUpAnswer = true
  draw(gateway)
  await settle()
  await addNotes(gateway, "bun")
  expect(host.acceptAppSetup).toHaveBeenCalledWith(
    expect.objectContaining({ server: { entry: "server/main.mjs", runtime: "bun" } }),
    expect.anything(),
    [],
  )
  expect(gateway.install).toHaveBeenCalledWith(expect.anything(), "a".repeat(64), "req", {
    turnedOff: [],
    mountedSidebar: false,
  })
  expect(gateway.issueCredential).toHaveBeenCalledWith("notes", "req", DIGEST)
  expect(host.handInstalledAppCredential).toHaveBeenCalledWith(
    "notes",
    "secret-for-notes",
    1,
  )
  expect(host.acceptAppSetup.mock.invocationCallOrder.at(-1) ?? 0).toBeLessThan(
    host.handInstalledAppCredential.mock.invocationCallOrder[0] ?? 0,
  )

  await press('[data-installed-app-open="notes"]')
  expect(gateway.issueCredential).toHaveBeenCalledTimes(2)
  expect(host.handInstalledAppCredential.mock.invocationCallOrder[1]).toBeLessThan(
    host.openInstalledApp.mock.invocationCallOrder[0] ?? 0,
  )
  await press('[data-installed-app-open="notes"]')
  expect(gateway.issueCredential).toHaveBeenCalledTimes(3)
  expect(host.openInstalledApp).toHaveBeenCalledTimes(2)
})

it("[PLUGIN-004|unit|all-gateway-asks-off] opens a server app whose person turned off every gateway ask, with no credential", async () => {
  const gateway = keeping()
  gateway.issueCredential.mockRejectedValue(
    new NessaRpcError("plugin_requests_nothing", "App requests no capabilities"),
  )
  setUpAnswer = true
  draw(gateway)
  await settle()
  await addNotes(gateway, "bun")
  expect(container.textContent).not.toContain("App requests no capabilities")
  await press('[data-installed-app-open="notes"]')
  expect(gateway.issueCredential).toHaveBeenCalledTimes(2)
  expect(host.handInstalledAppCredential).not.toHaveBeenCalled()
  expect(host.openInstalledApp).toHaveBeenCalledTimes(1)
})

it("issues no credential under a server the host says is running", async () => {
  const gateway = keeping()
  setUpAnswer = true
  draw(gateway)
  await settle()
  await addNotes(gateway, "node")
  expect(gateway.issueCredential).toHaveBeenCalledTimes(1)
  host.runningInstalledApps.mockResolvedValue(["notes"])
  await press('[data-installed-app-open="notes"]')
  expect(gateway.issueCredential).toHaveBeenCalledTimes(1)
  expect(host.openInstalledApp).toHaveBeenCalledTimes(1)
})

it("starts again an app opened while its credential was replaced", async () => {
  const gateway = keeping()
  setUpAnswer = true
  draw(gateway)
  await settle()
  await addNotes(gateway, "node")
  host.stopInstalledApp.mockClear()
  host.runningInstalledApps
    .mockResolvedValueOnce([])
    .mockResolvedValueOnce([])
    .mockResolvedValueOnce(["notes"])
  await press('[data-installed-app-open="notes"]')
  expect(gateway.issueCredential).toHaveBeenCalledTimes(2)
  expect(host.stopInstalledApp).toHaveBeenCalledWith("notes")
  expect(host.handInstalledAppCredential.mock.invocationCallOrder[1]).toBeLessThan(
    host.stopInstalledApp.mock.invocationCallOrder[0] ?? 0,
  )
  expect(host.stopInstalledApp.mock.invocationCallOrder[0]).toBeLessThan(
    host.openInstalledApp.mock.invocationCallOrder[0] ?? 0,
  )
})

it("hands a page no credential", async () => {
  const gateway = keeping()
  setUpAnswer = true
  draw(gateway)
  await settle()
  await addNotes(gateway)
  await press('[data-installed-app-open="notes"]')
  expect(gateway.issueCredential).not.toHaveBeenCalled()
  expect(host.handInstalledAppCredential).not.toHaveBeenCalled()
})

it("says the chats an app started, and Stop ends the ones still running", async () => {
  const gateway = keeping()
  gateway.installed_.set("notes", {
    pluginId: "notes",
    packageVersion: "1.0.0",
    digest: DIGEST,
    views: [wholeAppView],
    commands: [],
    sessions: 3,
    running: 2,
  })
  gateway.installed_.set("maps", {
    pluginId: "maps",
    packageVersion: "1.0.0",
    digest: DIGEST,
    views: [wholeAppView],
    commands: [],
    sessions: 0,
    running: 0,
  })
  draw(gateway)
  await settle()
  const notes = container.querySelector('[data-installed-app="notes"]')
  expect(standing("notes")).toContain("3 chats, 2 running")
  expect(notes?.hasAttribute("data-installed-app-running")).toBe(true)
  expect(
    container.querySelector('[data-installed-app="maps"]')?.textContent,
  ).not.toContain("chat")
  expect(container.querySelector('[data-installed-app-open="maps"]')).not.toBeNull()

  await press('[data-installed-app-stop="notes"]')
  expect(host.stopInstalledApp).toHaveBeenCalledWith("notes")
  expect(gateway.stop).toHaveBeenCalledWith("notes", "req")
  await settle()
  expect(standing("notes")).toContain("3 chats")
  expect(standing("notes")).not.toContain("running")
  expect(container.querySelector('[data-installed-app-open="notes"]')).not.toBeNull()
})

it("asks the gateway to stop an app's chats even when none showed running", async () => {
  const gateway = keeping()
  gateway.installed_.set("notes", {
    pluginId: "notes",
    packageVersion: "1.0.0",
    digest: DIGEST,
    views: [wholeAppView],
    commands: [],
    sessions: 1,
    running: 0,
  })
  host.runningInstalledApps.mockResolvedValue(["notes"])
  draw(gateway)
  await settle()
  expect(standing("notes")).toContain("1 chat")
  await press('[data-installed-app-stop="notes"]')
  expect(host.stopInstalledApp).toHaveBeenCalledWith("notes")
  expect(gateway.stop).toHaveBeenCalledWith("notes", "req")
})

it("installs a published page through the same steps as Add, and nothing on Cancel", async () => {
  const gateway = keeping()
  let install: ReturnType<typeof useInstallPage>
  const installing = (appId: string, page: string) => {
    if (!install) throw new Error("no install")
    return install(appId, page)
  }
  function Probe() {
    install = useInstallPage()
    return null
  }
  await act(async () =>
    root.render(
      <ClockProvider now={() => 1000} elapsed={() => 1000}>
        <InstalledAppsProvider gateway={gateway} requestId={() => "r1"} installable>
          <Probe />
        </InstalledAppsProvider>
      </ClockProvider>,
    ),
  )
  setUpAnswer = false
  const cancelled = installing("benchmarks", "PGgxPg==")
  await answerSheets()
  await expect(cancelled).resolves.toBe(false)
  expect(gateway.pageStarter).toHaveBeenLastCalledWith("benchmarks", "1.0.0", "PGgxPg==")
  expect(gateway.install).not.toHaveBeenCalled()
  setUpAnswer = true
  const accepted = installing("benchmarks", "PGgxPg==")
  await answerSheets()
  await expect(accepted).resolves.toBe(true)
  expect(gateway.install).toHaveBeenCalledTimes(1)
  expect(host.acceptAppSetup).toHaveBeenLastCalledWith(
    expect.objectContaining({ pluginId: "benchmarks" }),
    expect.anything(),
    expect.anything(),
  )
  expect(host.openInstalledApp).toHaveBeenCalled()
  await act(async () =>
    root.render(
      <ClockProvider now={() => 1000} elapsed={() => 1000}>
        <InstalledAppsProvider gateway={gateway} installable={false}>
          <Probe />
        </InstalledAppsProvider>
      </ClockProvider>,
    ),
  )
  expect(install).toBeUndefined()
})

it("shows switches only for what an app asks for on this computer, and turns them through the host", async () => {
  const gateway = keeping()
  gateway.installed_.set("notes", {
    pluginId: "notes",
    packageVersion: "1.0.0",
    digest: DIGEST,
    views: [wholeAppView],
    commands: [],
  })
  gateway.installed_.set("todo", {
    pluginId: "todo",
    packageVersion: "1.0.0",
    digest: DIGEST,
    views: [wholeAppView],
    commands: [],
  })
  let granted = ["notifications", "tray"]
  host.installedAppGrants.mockImplementation(async (appId: string) =>
    appId === "notes"
      ? { requested: ["notifications", "tray"], granted }
      : { requested: [], granted: [] },
  )
  host.setInstalledAppGrant.mockImplementation(
    async (_appId: string, request: string, on: boolean) => {
      granted = on ? [...granted, request] : granted.filter((each) => each !== request)
      return { requested: ["notifications", "tray"], granted }
    },
  )
  draw(gateway)
  await settle()
  expect(container.querySelector('[data-installed-app-grants="todo"]')).toBeNull()
  const switches = container.querySelectorAll<HTMLElement>(
    '[data-installed-app-grants="notes"] [role="switch"]',
  )
  expect(switches).toHaveLength(2)
  expect(switches[0]?.getAttribute("aria-checked")).toBe("true")
  await act(async () => switches[0]?.click())
  await settle()
  expect(host.setInstalledAppGrant).toHaveBeenCalledWith("notes", "notifications", false)
  const after = container.querySelectorAll<HTMLElement>(
    '[data-installed-app-grants="notes"] [role="switch"]',
  )
  expect(after[0]?.getAttribute("aria-checked")).toBe("false")
})

it("says why a switch did not turn, and shows what the host holds after", async () => {
  const gateway = keeping()
  gateway.installed_.set("notes", {
    pluginId: "notes",
    packageVersion: "1.0.0",
    digest: DIGEST,
    views: [wholeAppView],
    commands: [],
  })
  let granted = ["notifications"]
  host.installedAppGrants.mockImplementation(async () => ({
    requested: ["notifications"],
    granted,
  }))
  host.setInstalledAppGrant.mockImplementation(async () => {
    granted = []
    throw new Error("the change was made but not recorded")
  })
  draw(gateway)
  await settle()
  const notices = () =>
    container.querySelector<HTMLElement>(
      '[data-installed-app-grants="notes"] [role="switch"]',
    )
  expect(notices()?.getAttribute("aria-checked")).toBe("true")
  await act(async () => notices()?.click())
  await settle()
  expect(container.querySelector('[data-refused="notes"]')?.textContent).toBeTruthy()
  expect(notices()?.getAttribute("aria-checked")).toBe("false")
})

it("hands no credential to a program this computer has not let run, and asks before it does", async () => {
  const gateway = keeping()
  gateway.installed_.set("notes", {
    pluginId: "notes",
    packageVersion: "1.0.0",
    digest: DIGEST,
    views: [wholeAppView],
    commands: [],
  })
  gateway.servers_.set("notes", "node")
  let granted: string[] = []
  host.installedAppGrants.mockImplementation(async () => ({
    requested: ["localCode"],
    granted,
  }))
  host.setInstalledAppGrant.mockImplementation(
    async (_appId: string, request: string, on: boolean) => {
      granted = on ? [request] : []
      return { requested: ["localCode"], granted }
    },
  )
  draw(gateway)
  await settle()
  await press('[data-installed-app-open="notes"]')
  expect(gateway.issueCredential).not.toHaveBeenCalled()
  expect(host.openInstalledApp).toHaveBeenCalledTimes(1)

  const program = () =>
    container.querySelector<HTMLElement>(
      '[data-installed-app-grants="notes"] [role="switch"]',
    )
  expect(program()?.getAttribute("aria-checked")).toBe("false")
  await act(async () => program()?.click())
  await settle()
  expect(host.setInstalledAppGrant).toHaveBeenCalledWith("notes", "localCode", true)
  expect(gateway.issueCredential).toHaveBeenCalledTimes(1)
  expect(host.handInstalledAppCredential).toHaveBeenCalledWith(
    "notes",
    "secret-for-notes",
    1,
  )

  await act(async () => program()?.click())
  await settle()
  expect(host.setInstalledAppGrant).toHaveBeenLastCalledWith("notes", "localCode", false)
  expect(gateway.revokeCredentials).toHaveBeenCalledWith("notes", expect.any(String))
  expect(program()?.getAttribute("aria-checked")).toBe("false")

  granted = ["localCode"]
  await act(async () => gateway.revokeCredentials.mockClear())
  host.setInstalledAppGrant.mockImplementationOnce(async () => {
    granted = []
    throw new Error("the change was made but not recorded")
  })
  await press('[data-installed-app-open="notes"]')
  expect(program()?.getAttribute("aria-checked")).toBe("true")
  await act(async () => program()?.click())
  await settle()
  expect(host.setInstalledAppGrant).toHaveBeenLastCalledWith("notes", "localCode", false)
  expect(gateway.revokeCredentials).toHaveBeenCalledWith("notes", expect.any(String))
  expect(container.querySelector('[data-refused="notes"]')?.textContent).toBeTruthy()
  expect(program()?.getAttribute("aria-checked")).toBe("false")
})

it("[PLUGIN-004|unit|sheet-writes-each-owner] writes each answer to its owner: off kept off, computer told, pinned where asked", async () => {
  const gateway = keeping()
  const asking = checked("notes", "1.0.0")
  gateway.catalogueRead.mockResolvedValueOnce({
    ...asking,
    review: {
      ...asking.review,
      requestedCapabilities: ["sessions.read", "sessions.read.everywhere"],
      desktop: ["notifications", "tray"],
      views: [{ ...wholeAppView, places: ["sidebar", "pane"] }],
    },
  })
  draw(gateway)
  await settle()
  act(() => void add?.({ appId: "notes", digest: DIGEST, name: "Notes" }))
  await settle()
  expect(document.querySelector('[data-setup-trust="local"]')?.textContent).toBe(
    "A local app. Nessa hasn’t checked it.",
  )
  expect(
    document.querySelector('[data-setup-critical="sessions.read.everywhere"]'),
  ).not.toBeNull()
  for (const name of ["sessions.read", "tray"]) {
    const toggle = document.querySelector<HTMLButtonElement>(
      `[data-setup-ask="${name}"] [role="switch"]`,
    )
    act(() => toggle?.click())
  }
  setUpAnswer = true
  await answerSheets()
  expect(host.acceptAppSetup).toHaveBeenCalledWith(
    expect.objectContaining({ pluginId: "notes" }),
    expect.anything(),
    ["notifications"],
  )
  expect(gateway.install).toHaveBeenCalledWith(
    expect.anything(),
    expect.any(String),
    "req",
    { turnedOff: ["sessions.read", "sessions.read.everywhere"], mountedSidebar: true },
  )
  expect(gateway.setPermission).not.toHaveBeenCalled()
  expect(gateway.setMounted).not.toHaveBeenCalled()
})

it("[PLUGIN-013|unit|unset-not-opened] offers no Open or Pin for an app whose setup didn't finish, only Uninstall", async () => {
  const gateway = keeping()
  gateway.installed_.set("notes", {
    pluginId: "notes",
    packageVersion: "1.0.0",
    digest: DIGEST,
    views: [wholeAppView],
    commands: [],
    setup: { step: "row", trust: "local" },
  })
  gateway.installed_.set("maps", {
    pluginId: "maps",
    packageVersion: "1.0.0",
    digest: DIGEST,
    views: [wholeAppView],
    commands: [],
    setup: { step: "live", trust: "local" },
  })
  draw(gateway)
  await settle()
  const notes = container.querySelector('[data-installed-app="notes"]')
  expect(notes?.hasAttribute("data-installed-app-unset")).toBe(true)
  expect(standing("notes")).toContain("Setup didn’t finish")
  expect(container.querySelector('[data-installed-app-open="notes"]')).toBeNull()
  expect(container.querySelector('[data-installed-app-mount="notes"]')).toBeNull()
  expect(container.querySelector('[data-installed-app-uninstall="notes"]')).not.toBeNull()
  expect(container.querySelector('[data-installed-app-open="maps"]')).not.toBeNull()
  expect(container.querySelector('[data-installed-app-mount="maps"]')).not.toBeNull()
})

function probeInstallPage(gateway: InstalledAppsGateway) {
  const probe: { install: ReturnType<typeof useInstallPage> } = { install: undefined }
  function Probe() {
    probe.install = useInstallPage()
    return null
  }
  return {
    probe,
    draw: () =>
      act(async () =>
        root.render(
          <ClockProvider now={() => 1000} elapsed={() => 1000}>
            <InstalledAppsProvider gateway={gateway} requestId={() => "u"} installable>
              <Probe />
            </InstalledAppsProvider>
          </ClockProvider>,
        ),
      ),
  }
}

it("[PLUGIN-005|test|local-update-asks-again] shows the setup sheet again for a local app's new version, opened with what the person left off", async () => {
  const gateway = keeping()
  gateway.installed_.set("notes", {
    pluginId: "notes",
    packageVersion: "1.0.0",
    digest: DIGEST,
    views: [wholeAppView],
    commands: [],
  })
  updating.review = {
    requestedCapabilities: ["sessions.read", "sessions.change"],
    desktop: ["notifications", "tray"],
    digest: "b".repeat(64),
  }
  updating.turnedOff = ["sessions.change"]
  host.installedAppGrants.mockResolvedValue({
    requested: ["notifications"],
    granted: [],
  })
  const { probe, draw } = probeInstallPage(gateway)
  await draw()
  await settle()
  const cancelled = probe.install?.("notes", "PGgxPg==")
  await settle()
  const sheet = document.querySelector("[data-setup-sheet]")
  expect(sheet?.getAttribute("data-setup-purpose")).toBe("update")
  expect(document.querySelector("[data-setup-trust]")?.textContent).toBe(
    "A local app. Nessa hasn’t checked it.",
  )
  const switched = (name: string) =>
    document
      .querySelector(`[data-setup-ask="${name}"] [role="switch"]`)
      ?.getAttribute("aria-checked")
  expect(switched("sessions.read")).toBe("true")
  expect(switched("sessions.change")).toBe("false")
  expect(switched("notifications")).toBe("false")
  expect(switched("tray")).toBe("true")
  expect(document.querySelector("[data-setup-place]")).toBeNull()
  setUpAnswer = false
  await answerSheets()
  await expect(cancelled).resolves.toBe(false)
  expect(gateway.update).toHaveBeenCalledTimes(1)
  expect(gateway.update).toHaveBeenLastCalledWith(expect.anything(), "u")
  expect(host.acceptAppSetup).not.toHaveBeenCalled()
  expect(host.openInstalledApp).not.toHaveBeenCalled()
  expect(gateway.install).not.toHaveBeenCalled()

  setUpAnswer = true
  const accepted = probe.install?.("notes", "PGgxPg==")
  await answerSheets()
  await expect(accepted).resolves.toBe(true)
  expect(gateway.update).toHaveBeenLastCalledWith(expect.anything(), "u", {
    reviewedDigest: "b".repeat(64),
    turnedOff: ["sessions.change"],
  })
  expect(host.acceptAppSetup).toHaveBeenCalledWith(
    expect.objectContaining({ pluginId: "notes", digest: "b".repeat(64) }),
    expect.anything(),
    ["tray"],
  )
  expect(gateway.install).not.toHaveBeenCalled()
})

it("installs a version on its check alone with no sheet, keeping this computer's grants", async () => {
  const gateway = keeping()
  gateway.installed_.set("notes", {
    pluginId: "notes",
    packageVersion: "1.0.0",
    digest: DIGEST,
    views: [wholeAppView],
    commands: [],
  })
  updating.onCheck = true
  updating.review = { desktop: ["notifications"], trust: "team", digest: "c".repeat(64) }
  host.installedAppGrants.mockResolvedValue({
    requested: ["notifications", "tray"],
    granted: ["notifications", "tray"],
  })
  const { probe, draw } = probeInstallPage(gateway)
  await draw()
  await settle()
  const updated = probe.install?.("notes", "PGgxPg==")
  await answerSheets()
  await expect(updated).resolves.toBe(true)
  expect(sheetsShown).toEqual([])
  expect(gateway.update).toHaveBeenCalledTimes(1)
  expect(host.acceptAppSetup).toHaveBeenCalledWith(
    expect.objectContaining({ pluginId: "notes", digest: "c".repeat(64) }),
    expect.anything(),
    ["notifications"],
  )
  expect(host.openInstalledApp).toHaveBeenCalled()
})

it("[PLUGIN-005|test|wider-update-asks-again] hands two overlapping updates to this computer in the order they were made", async () => {
  const gateway = keeping()
  gateway.installed_.set("notes", {
    pluginId: "notes",
    packageVersion: "1.0.0",
    digest: DIGEST,
    views: [wholeAppView],
    commands: [],
  })
  updating.onCheck = true
  let releaseFirst: () => void = () => undefined
  host.installedAppGrants.mockImplementationOnce(
    () =>
      new Promise((resolve) => {
        releaseFirst = () => resolve({ requested: [], granted: [] })
      }),
  )
  const order: string[] = []
  const starters: string[] = ["a", "b"]
  gateway.pageStarter.mockImplementation(async (appId: string, version: string) => {
    const made = checked(appId, version)
    return { ...made, package: { ...made.package, manifest: starters.shift() ?? "" } }
  })
  gateway.update.mockImplementation(async (pkg) => {
    order.push(`update ${pkg.manifest}`)
    const review = {
      ...checked("notes", "1.1.0").review,
      digest: pkg.manifest.padEnd(64, "0"),
    }
    return {
      kind: "updated",
      app: {
        pluginId: "notes",
        packageVersion: "1.1.0",
        digest: review.digest,
        views: [wholeAppView],
        commands: [],
      },
      review,
    }
  })
  host.acceptAppSetup.mockImplementation(async (review) => {
    order.push(`accept ${(review as { digest: string }).digest.slice(0, 1)}`)
  })
  const { probe, draw } = probeInstallPage(gateway)
  await draw()
  await settle()
  const first = probe.install?.("notes", "a")
  const second = probe.install?.("notes", "b")
  await settle()
  expect(order).toEqual(["update a"])
  releaseFirst()
  await settle()
  await expect(first).resolves.toBe(true)
  await expect(second).resolves.toBe(true)
  expect(order).toEqual(["update a", "accept a", "update b", "accept b"])
})

it("[PLUGIN-005|test|wider-update-asks-again] opens no sheet for an update a replaced gateway answers late", async () => {
  const gateway = keeping()
  gateway.installed_.set("notes", {
    pluginId: "notes",
    packageVersion: "1.0.0",
    digest: DIGEST,
    views: [wholeAppView],
    commands: [],
  })
  const answering = gateway.update.getMockImplementation()
  if (!answering) throw new Error("the gateway has no update")
  let release: () => void = () => undefined
  const held = new Promise<void>((resolve) => {
    release = resolve
  })
  gateway.update.mockImplementation(async (...asked) => {
    await held
    return answering(...asked)
  })
  const { probe, draw } = probeInstallPage(gateway)
  await draw()
  await settle()
  const updated = probe.install?.("notes", "PGgxPg==")
  await settle()
  expect(gateway.update).toHaveBeenCalledTimes(1)
  await probeInstallPage(keeping()).draw()
  release()
  setUpAnswer = true
  await answerSheets()
  await expect(updated).resolves.toBe(false)
  expect(sheetsShown).toEqual([])
  expect(gateway.update).toHaveBeenCalledTimes(1)
})

it("[PLUGIN-005|test|wider-update-asks-again] says an updated app is not placed here when this computer's grants can't be read", async () => {
  const gateway = keeping()
  gateway.installed_.set("notes", {
    pluginId: "notes",
    packageVersion: "1.0.0",
    digest: DIGEST,
    views: [wholeAppView],
    commands: [],
  })
  updating.onCheck = true
  host.installedAppGrants.mockRejectedValue(new Error("disk"))
  const { probe, draw } = probeInstallPage(gateway)
  await draw()
  await settle()
  const refused = probe.install?.("notes", "PGgxPg==").catch((cause: unknown) => cause)
  await settle()
  expect(await refused).toBeInstanceOf(AppNotPlacedError)
})

const notes = (over: Partial<InstalledPlugin> = {}): InstalledPlugin => ({
  pluginId: "notes",
  packageVersion: "1.0.0",
  digest: DIGEST,
  views: [wholeAppView],
  commands: [],
  ...over,
})

const refused = () => container.querySelector("[data-refused]")

it("[PLUGIN-022|test|uninstall-asks-first] uninstalls only on the person's yes, having said what goes with the app", async () => {
  const gateway = keeping()
  gateway.installed_.set("notes", notes())
  draw(gateway)
  await settle()
  await press('[data-installed-app-uninstall="notes"]')
  const dialog = document.querySelector("[data-uninstall-app]")
  expect(dialog?.textContent).toContain("Uninstall notes?")
  expect(dialog?.textContent).toContain("Its project and chats are deleted, for good.")
  expect(gateway.uninstall).not.toHaveBeenCalled()
  act(() => document.querySelector<HTMLButtonElement>("[data-uninstall-cancel]")?.click())
  await settle()
  expect(gateway.uninstall).not.toHaveBeenCalled()
  expect(host.stopInstalledApp).not.toHaveBeenCalled()
  await uninstall("notes")
  expect(gateway.uninstall).toHaveBeenCalledTimes(1)
  expect(container.querySelector('[data-app-page="notes"]')).toBeNull()
})

it("[PLUGIN-022|test|app-page-settles-it] shows the app in the sidebar and takes it out again", async () => {
  const gateway = keeping()
  gateway.installed_.set("notes", notes())
  draw(gateway)
  await settle()
  const pinned = () =>
    container.querySelector<HTMLElement>(
      '[data-installed-app-mount="notes"] [role="switch"]',
    )
  expect(pinned()?.getAttribute("aria-checked")).toBe("false")
  act(() => pinned()?.click())
  await settle()
  expect(gateway.setMounted).toHaveBeenLastCalledWith("notes", true, "req")
  expect(pinned()?.getAttribute("aria-checked")).toBe("true")
  act(() => pinned()?.click())
  await settle()
  expect(gateway.setMounted).toHaveBeenLastCalledWith("notes", false, "req")
  expect(pinned()?.getAttribute("aria-checked")).toBe("false")
})

it.each([
  ["offers no place in the sidebar to an app", false, false],
  ["still takes out of the sidebar an app", true, true],
])(
  "[COMPANION-005|unit|focus-is-not-a-pane] %s that only stands beside chats",
  async (_, mountedSidebar, offered) => {
    const gateway = keeping()
    const beside = { ...wholeAppView, places: ["focus" as const] }
    gateway.installed_.set("notes", { ...notes(), views: [beside], mountedSidebar })
    draw(gateway)
    await settle()
    expect(container.querySelector('[data-app-page="notes"]')).not.toBeNull()
    expect(
      container.querySelector('[data-installed-app-mount="notes"] [role="switch"]') !==
        null,
    ).toBe(offered)
  },
)

it("[PLUGIN-022|test|one-change-at-a-time] starts no second change, of this app or another, while one runs", async () => {
  const gateway = keeping()
  gateway.installed_.set("notes", notes({ running: 1, sessions: 1 }))
  gateway.installed_.set("maps", notes({ pluginId: "maps" }))
  let end: () => void = () => undefined
  gateway.stop.mockImplementationOnce(
    () => new Promise<number>((resolve) => (end = () => resolve(1))),
  )
  draw(gateway)
  await settle()
  await press('[data-installed-app-stop="notes"]')
  await press('[data-installed-app-stop="notes"]')
  await press('[data-installed-app-open="maps"]')
  expect(container.querySelector('[data-installed-app-stop="notes"]')?.textContent).toBe(
    "Stopping…",
  )
  expect(gateway.stop).toHaveBeenCalledTimes(1)
  expect(host.openInstalledApp).not.toHaveBeenCalled()
  for (const each of container.querySelectorAll('[role="switch"]'))
    expect(each.hasAttribute("disabled")).toBe(true)
  end()
  await settle()
  await press('[data-installed-app-open="maps"]')
  expect(host.openInstalledApp).toHaveBeenCalledTimes(1)
})

it("[PLUGIN-022|test|refusal-names-its-app] says a refusal against its app until the next change, and nothing of a replaced gateway's", async () => {
  const gateway = keeping()
  gateway.installed_.set("notes", notes())
  host.openInstalledApp.mockRejectedValueOnce(new Error("no display"))
  draw(gateway)
  await settle()
  await press('[data-installed-app-open="notes"]')
  expect(refused()?.getAttribute("data-refused")).toBe("notes")
  expect(refused()?.textContent).toBe("That didn’t work. Try again.")
  await press('[data-installed-app-open="notes"]')
  expect(refused()).toBeNull()

  let refuse: (cause: Error) => void = () => undefined
  gateway.read.mockImplementationOnce(
    () => new Promise<CheckedAppPackage>((_, reject) => (refuse = reject)),
  )
  await press('[data-installed-app-open="notes"]')
  const second = keeping()
  second.installed_.set("notes", notes())
  draw(second)
  await settle()
  refuse(new Error("closed"))
  await settle()
  expect(refused()).toBeNull()
  await press('[data-installed-app-open="notes"]')
  expect(second.read).toHaveBeenCalledTimes(1)
})

function drawWith(gateway: InstalledAppsGateway, screen: React.ReactNode) {
  const draws = (shown: React.ReactNode, from = gateway) =>
    act(() =>
      root.render(
        <ToastsProvider toasts={toasts}>
          <InstalledAppsProvider gateway={from} requestId={() => "req"}>
            {shown}
          </InstalledAppsProvider>
        </ToastsProvider>,
      ),
    )
  const toasts = createToasts({ now: () => 0, after: () => () => {} })
  draws(screen)
  return {
    leave: () => draws(null),
    moveTo: (next: InstalledAppsGateway) => draws(null, next),
    told: () => toasts.state().toasts.map(({ title, body }) => [title, body]),
  }
}

it.each([true, false])(
  "[PLUGIN-022|test|told-after-leaving] tells a change that failed in a notice once Plugins was left: %s",
  async (leaves) => {
    const gateway = keeping()
    gateway.installed_.set("notes", notes())
    let refuse: (cause: Error) => void = () => undefined
    gateway.read.mockImplementationOnce(
      () => new Promise<CheckedAppPackage>((_, reject) => (refuse = reject)),
    )
    const { leave, told } = drawWith(gateway, <Apps />)
    await settle()
    await press('[data-installed-app-open="notes"]')
    if (leaves) leave()
    refuse(new Error("closed"))
    await settle()
    expect(told()).toEqual(
      leaves ? [["Couldn’t open Notes", "That didn’t work. Try again."]] : [],
    )
  },
)

it.each([true, false])(
  "[PLUGIN-022|test|told-after-leaving] tells a permission that was refused in a notice once its page was left: %s",
  async (leaves) => {
    const gateway = keeping()
    gateway.installed_.set("notes", notes())
    const requested = ["sessions.read"] as PluginRight[]
    gateway.permissions.mockResolvedValue({ requested, turnedOff: [] } as never)
    let refuse: (cause: Error) => void = () => undefined
    gateway.setPermission.mockImplementationOnce(
      () => new Promise<PluginRight[]>((_, reject) => (refuse = reject)),
    )
    const { leave, told } = drawWith(
      gateway,
      <AppPermissions appId="notes" digest={DIGEST} name="Notes" heading={() => null} />,
    )
    await settle()
    await press('[data-app-permission="sessions.read"] [role="switch"]')
    expect(gateway.setPermission).toHaveBeenCalledTimes(1)
    if (leaves) leave()
    refuse(new NessaRpcError("not_allowed", "no"))
    await settle()
    expect(told()).toEqual(
      leaves
        ? [
            [
              "Couldn’t change what Notes may do in Nessa",
              "Only an administrator can change this.",
            ],
          ]
        : [],
    )
  },
)

async function unpinItem() {
  return vi.waitFor(async () => {
    await act(async () => {
      container
        .querySelector("button")
        ?.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true }))
    })
    const found = [...document.querySelectorAll<HTMLElement>("[role=menuitem]")].find(
      ({ textContent }) => textContent === "Unpin from sidebar",
    )
    if (!found) throw new Error("the menu did not open")
    return found
  })
}

it("[PLUGIN-022|test|told-after-leaving] says that an app is still in the sidebar when it couldn't be taken out", async () => {
  const gateway = keeping()
  gateway.installed_.set("notes", notes({ mountedSidebar: true }))
  gateway.setMounted.mockRejectedValueOnce(new Error("closed"))
  const { told } = drawWith(
    gateway,
    <Provider store={configureStore({ reducer: () => ({}) })}>
      <MountedAppMenu appId="notes" />
    </Provider>,
  )
  await settle()
  const unpin = await unpinItem()
  await act(async () => unpin.click())
  await settle()
  expect(told()).toEqual([
    ["Couldn’t change Notes in the sidebar", "That didn’t work. Try again."],
  ])
})

it("[PLUGIN-022|test|replaced-gateway-changes-nothing] tells nothing of an unpin that a replaced gateway refused", async () => {
  const gateway = keeping()
  gateway.installed_.set("notes", notes({ mountedSidebar: true }))
  let refuse: (cause: Error) => void = () => undefined
  gateway.setMounted.mockImplementationOnce(
    () => new Promise<never>((_, reject) => (refuse = reject)),
  )
  const { told, moveTo } = drawWith(
    gateway,
    <Provider store={configureStore({ reducer: () => ({}) })}>
      <MountedAppMenu appId="notes" />
    </Provider>,
  )
  await settle()
  const unpin = await unpinItem()
  await act(async () => unpin.click())
  expect(gateway.setMounted).toHaveBeenCalledTimes(1)
  moveTo(keeping())
  refuse(new Error("closed"))
  await settle()
  expect(told()).toEqual([])
})

it.each([true, false])(
  "[PLUGIN-022|test|replaced-gateway-changes-nothing] tells a failed sign-in only while its gateway is the one in use: replaced %s",
  async (replaced) => {
    const gateway = keeping()
    gateway.installed_.set("notes", notes())
    const requested = ["sessions.read"] as PluginRight[]
    gateway.permissions.mockResolvedValue({ requested, turnedOff: [] } as never)
    gateway.setPermission.mockResolvedValueOnce(["sessions.read"] as PluginRight[])
    let refuse: (cause: Error) => void = () => undefined
    gateway.read.mockImplementationOnce(
      () => new Promise<CheckedAppPackage>((_, reject) => (refuse = reject)),
    )
    const { leave, told, moveTo } = drawWith(
      gateway,
      <AppPermissions appId="notes" digest={DIGEST} name="Notes" heading={() => null} />,
    )
    await settle()
    await press('[data-app-permission="sessions.read"] [role="switch"]')
    await settle()
    expect(gateway.read).toHaveBeenCalledTimes(1)
    leave()
    if (replaced) moveTo(keeping())
    refuse(new Error("closed"))
    await settle()
    expect(told()).toEqual(
      replaced
        ? []
        : [
            [
              "Notes couldn’t sign in again",
              "Open it from Settings › Plugins to sign it in.",
            ],
          ],
    )
  },
)
