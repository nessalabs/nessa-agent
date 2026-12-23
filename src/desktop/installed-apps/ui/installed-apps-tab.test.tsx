// @vitest-environment jsdom
import * as React from "react"
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, expect, it, vi } from "vitest"
import { ClockProvider } from "../../../clock"
import {
  NessaRpcError,
  type AppRight,
  type AppUpdate,
  type AppUpdateApproval,
  type AppServerRuntime,
  type CheckedAppPackage,
  type InstalledApp,
} from "@nessa/client"
import {
  AppNotPlacedError,
  type InstalledAppsGateway,
} from "../adapters/installed-apps-gateway"
import { InstalledAppsProvider } from "./installed-apps-context"
import { InstalledAppsTab, useInstallPage } from "./installed-apps-tab"
import { wholeAppView } from "../model/app-views"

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
  // Dynamic apps here were installed with this computer's yes: their
  // program may run, so they are handed a credential.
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
  server?: AppServerRuntime,
): CheckedAppPackage {
  return {
    package: {
      manifest: btoa(`${appId}@${packageVersion}`),
      assets: [{ path: "index.html", bytes: btoa("<h1>hi</h1>") }],
    },
    review: {
      appId,
      packageVersion,
      entrypoint: "index.html",
      assetCount: 1,
      digest: "a".repeat(64),
      requestedCapabilities: server ? ["chats.read", "chats.change"] : [],
      desktop: [],
      views: server ? [] : [wholeAppView],
      trust: "local",
      ...(server ? { server: { entry: "server/main.mjs", runtime: server } } : {}),
    },
  }
}

const updating: {
  onCheck: boolean
  turnedOff: AppRight[]
  review: Partial<CheckedAppPackage["review"]>
} = { onCheck: false, turnedOff: [], review: {} }

/** A gateway that keeps what it installs, as the real one does. */
function keeping() {
  const installed = new Map<string, InstalledApp>()
  const servers = new Map<string, AppServerRuntime>()
  const gateway = {
    starter: vi.fn(async (appId: string, version: string, server?: AppServerRuntime) => {
      if (appId === "Nope")
        throw new NessaRpcError("app_package_invalid", "invalid", undefined)
      if (server) servers.set(appId, server)
      return checked(appId, version, server)
    }),
    pageStarter: vi.fn(async (appId: string, version: string) => checked(appId, version)),
    review: vi.fn(async () => checked("x", "1").review),
    install: vi.fn(async (pkg: CheckedAppPackage["package"], digest: string) => {
      void pkg
      expect(digest).toBe("a".repeat(64))
      const app = {
        appId: "notes",
        packageVersion: "1.0.0",
        digest: DIGEST,
        views: [wholeAppView],
        commands: [],
      }
      installed.set(app.appId, app)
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
          appId: "notes",
          packageVersion: "1.1.0",
          digest: review.digest,
          views: [wholeAppView],
          commands: [],
        }
        if (approval === undefined && !updating.onCheck)
          return { kind: "asked", review, turnedOff: updating.turnedOff, added: [] }
        installed.set(app.appId, app)
        return { kind: "updated", app, review }
      },
    ),
    installed: vi.fn(async () => [...installed.values()]),
    read: vi.fn(async (appId: string) => checked(appId, "1.0.0", servers.get(appId))),
    uninstall: vi.fn(async (appId: string) => {
      installed.delete(appId)
    }),
    catalogue: vi.fn(async () => []),
    catalogueRead: vi.fn(async (appId: string) => checked(appId, "1.0.0")),
    setMounted: vi.fn(async (appId: string, sidebar: boolean) => {
      const current = installed.get(appId) ?? {
        appId,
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
    setPermission: vi.fn(async () => [] as AppRight[]),
    issueCredential: vi.fn(async (appId: string, requestId: string) => ({
      requestId,
      appId,
      credentialId: `credential-${appId}`,
      credential: `secret-for-${appId}`,
      capabilities: ["chats.read", "chats.change"] as AppRight[],
      expiresAt: 1,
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

function draw(gateway: InstalledAppsGateway) {
  act(() =>
    root.render(
      <ClockProvider now={() => 1000} elapsed={() => 1000}>
        <InstalledAppsProvider gateway={gateway} requestId={() => "req"}>
          <InstalledAppsTab />
        </InstalledAppsProvider>
      </ClockProvider>,
    ),
  )
}

function type(selector: string, value: string) {
  const input = container.querySelector<HTMLInputElement>(selector)
  const setter = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")?.set
  if (!input || !setter) throw new Error(`no field ${selector}`)
  act(() => {
    setter.call(input, value)
    input.dispatchEvent(new Event("input", { bubbles: true }))
  })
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
  type("[data-create-app-id]", "notes")
  await press("[data-create-app]")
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
  type("[data-create-app-id]", "notes")
  await press("[data-create-app]")
  expect(gateway.install).toHaveBeenCalledTimes(1)
  expect(host.acceptAppSetup).toHaveBeenCalledWith(
    expect.objectContaining({ appId: "notes", digest: "a".repeat(64) }),
    checked("notes", "1.0.0").package,
    expect.anything(),
  )
  expect(gateway.install.mock.invocationCallOrder[0]).toBeLessThan(
    host.acceptAppSetup.mock.invocationCallOrder[0] ?? 0,
  )
  expect(container.querySelector('[data-installed-app="notes"]')).not.toBeNull()
  expect(container.querySelector<HTMLInputElement>("[data-create-app-id]")?.value).toBe(
    "",
  )

  await press('[data-installed-app-open="notes"]')
  expect(host.openInstalledApp).toHaveBeenCalledWith(
    "notes",
    checked("notes", "1.0.0").package,
    "a".repeat(64),
  )

  await press('[data-installed-app-uninstall="notes"]')
  expect(host.stopInstalledApp).toHaveBeenCalledWith("notes")
  expect(gateway.uninstall).toHaveBeenCalledWith("notes", "req")
  expect(host.removeInstalledApp).toHaveBeenCalledWith("notes")
  expect(host.stopInstalledApp.mock.invocationCallOrder.at(-1)).toBeLessThan(
    host.removeInstalledApp.mock.invocationCallOrder[0] ?? 0,
  )
  expect(container.querySelector('[data-installed-app="notes"]')).toBeNull()
})

it("keeps only the launchers of apps the gateway lists after each read", async () => {
  const gateway = keeping()
  await gateway.install(checked("notes", "1.0.0").package, "a".repeat(64))
  draw(gateway)
  await settle()
  expect(host.keepOnlyInstalledApps).toHaveBeenLastCalledWith(["notes"])

  await press('[data-installed-app-uninstall="notes"]')
  expect(host.keepOnlyInstalledApps).toHaveBeenLastCalledWith([])

  // While a read is out nothing can change: no row and no Create to press.
  let answer: (apps: InstalledApp[]) => void = () => undefined
  gateway.installed.mockImplementationOnce(
    () => new Promise<InstalledApp[]>((resolve) => (answer = resolve)),
  )
  act(() => root.unmount())
  root = createRoot(container)
  draw(gateway)
  await settle()
  expect(
    container.querySelector<HTMLInputElement>("[data-create-app-id]")?.disabled,
  ).toBe(true)
  answer([])
  await settle()
  expect(
    container.querySelector<HTMLInputElement>("[data-create-app-id]")?.disabled,
  ).toBe(false)
})

it("says why the gateway refused a new app", async () => {
  const gateway = keeping()
  draw(gateway)
  await settle()
  type("[data-create-app-id]", "Nope")
  await press("[data-create-app]")
  expect(
    container.querySelector('[data-installed-apps-said="problem"]')?.textContent,
  ).toContain("isn’t a valid app id")
})

async function pickKind(value: string) {
  const trigger = container.querySelector<HTMLElement>(
    "[data-choice-trigger][data-create-app-kind], [data-create-app-kind] [data-choice-trigger]",
  )
  if (!trigger) throw new Error("no kind menu")
  await act(async () => {
    trigger.focus()
    trigger.dispatchEvent(
      new KeyboardEvent("keydown", { key: "Enter", bubbles: true, cancelable: true }),
    )
  })
  const option = document.querySelector<HTMLElement>(
    `[role="menuitemradio"][data-value="${value}"]`,
  )
  if (!option) throw new Error(`no kind ${value}`)
  await act(async () => option.click())
}

it("hands a new app with a server its credential, and only that app", async () => {
  const gateway = keeping()
  setUpAnswer = true
  draw(gateway)
  await settle()
  await pickKind("bun")
  type("[data-create-app-id]", "notes")
  await press("[data-create-app]")
  expect(gateway.starter).toHaveBeenCalledWith("notes", "1.0.0", "bun")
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
    new NessaRpcError("app_requests_nothing", "App requests no capabilities"),
  )
  setUpAnswer = true
  draw(gateway)
  await settle()
  await pickKind("bun")
  type("[data-create-app-id]", "notes")
  await press("[data-create-app]")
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
  await pickKind("node")
  type("[data-create-app-id]", "notes")
  await press("[data-create-app]")
  expect(gateway.issueCredential).toHaveBeenCalledTimes(1)
  // Opened from the Dock a moment ago: the list has not caught up, the host
  // has. Issuing would end the credential that server signed in with.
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
  await pickKind("node")
  type("[data-create-app-id]", "notes")
  await press("[data-create-app]")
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
  type("[data-create-app-id]", "notes")
  await press("[data-create-app]")
  expect(gateway.starter).toHaveBeenCalledWith("notes", "1.0.0", undefined)
  await press('[data-installed-app-open="notes"]')
  expect(gateway.issueCredential).not.toHaveBeenCalled()
  expect(host.handInstalledAppCredential).not.toHaveBeenCalled()
})

it("says the chats an app started, and Stop ends the ones still running", async () => {
  const gateway = keeping()
  gateway.installed_.set("notes", {
    appId: "notes",
    packageVersion: "1.0.0",
    digest: DIGEST,
    views: [wholeAppView],
    commands: [],
    conversations: 3,
    running: 2,
  })
  gateway.installed_.set("maps", {
    appId: "maps",
    packageVersion: "1.0.0",
    digest: DIGEST,
    views: [wholeAppView],
    commands: [],
    conversations: 0,
    running: 0,
  })
  draw(gateway)
  await settle()
  const notes = container.querySelector('[data-installed-app="notes"]')
  expect(notes?.textContent).toContain("3 chats, 2 running")
  // No window open, but its chats run: it can be stopped.
  expect(notes?.hasAttribute("data-installed-app-running")).toBe(true)
  // An app with no chats says nothing about them.
  expect(
    container.querySelector('[data-installed-app="maps"]')?.textContent,
  ).not.toContain("chat")
  expect(container.querySelector('[data-installed-app-open="maps"]')).not.toBeNull()

  await press('[data-installed-app-stop="notes"]')
  expect(host.stopInstalledApp).toHaveBeenCalledWith("notes")
  expect(gateway.stop).toHaveBeenCalledWith("notes", "req")
  await settle()
  const after = container.querySelector('[data-installed-app="notes"]')
  expect(after?.textContent).toContain("3 chats")
  expect(after?.textContent).not.toContain("running")
  expect(container.querySelector('[data-installed-app-open="notes"]')).not.toBeNull()
})

it("asks the gateway to stop an app's chats even when none showed running", async () => {
  const gateway = keeping()
  gateway.installed_.set("notes", {
    appId: "notes",
    packageVersion: "1.0.0",
    digest: DIGEST,
    views: [wholeAppView],
    commands: [],
    conversations: 1,
    running: 0,
  })
  host.runningInstalledApps.mockResolvedValue(["notes"])
  draw(gateway)
  await settle()
  expect(container.querySelector('[data-installed-app="notes"]')?.textContent).toContain(
    "1 chat",
  )
  // The count may predate a chat the app started since: Stop still asks.
  await press('[data-installed-app-stop="notes"]')
  expect(host.stopInstalledApp).toHaveBeenCalledWith("notes")
  expect(gateway.stop).toHaveBeenCalledWith("notes", "req")
})

it("installs a published page through the same steps as New app, and nothing on Cancel", async () => {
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
    expect.objectContaining({ appId: "benchmarks" }),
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
    appId: "notes",
    packageVersion: "1.0.0",
    digest: DIGEST,
    views: [wholeAppView],
    commands: [],
  })
  gateway.installed_.set("todo", {
    appId: "todo",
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
    appId: "notes",
    packageVersion: "1.0.0",
    digest: DIGEST,
    views: [wholeAppView],
    commands: [],
  })
  // The host took the grant away but could not keep its audit line.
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
  expect(
    container.querySelector('[data-installed-apps-said="problem"]')?.textContent,
  ).toBeTruthy()
  expect(notices()?.getAttribute("aria-checked")).toBe("false")
})

it("hands no credential to a program this computer has not let run, and asks before it does", async () => {
  const gateway = keeping()
  gateway.installed_.set("notes", {
    appId: "notes",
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
  // Installed from another client: Open runs it without a credential.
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

  // Turned off but not recorded: the credentials still go, and it is said.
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
  expect(
    container.querySelector('[data-installed-apps-said="problem"]')?.textContent,
  ).toBeTruthy()
  expect(program()?.getAttribute("aria-checked")).toBe("false")
})

it("[PLUGIN-004|unit|sheet-writes-each-owner] writes each answer to its owner: off kept off, computer told, pinned where asked", async () => {
  const gateway = keeping()
  const asking = checked("notes", "1.0.0")
  gateway.starter.mockResolvedValueOnce({
    ...asking,
    review: {
      ...asking.review,
      requestedCapabilities: ["chats.read", "chats.read.everywhere"],
      desktop: ["notifications", "tray"],
      views: [{ ...wholeAppView, places: ["sidebar", "pane"] }],
    },
  })
  draw(gateway)
  await settle()
  type("[data-create-app-id]", "notes")
  const create = container.querySelector<HTMLButtonElement>("[data-create-app]")
  act(() => create?.click())
  await settle()
  expect(document.querySelector('[data-setup-trust="local"]')?.textContent).toBe(
    "Local app · not checked by Nessa",
  )
  expect(
    document.querySelector('[data-setup-critical="chats.read.everywhere"]'),
  ).not.toBeNull()
  for (const name of ["chats.read", "tray"]) {
    const toggle = document.querySelector<HTMLButtonElement>(
      `[data-setup-ask="${name}"] [role="switch"]`,
    )
    act(() => toggle?.click())
  }
  setUpAnswer = true
  await answerSheets()
  expect(host.acceptAppSetup).toHaveBeenCalledWith(
    expect.objectContaining({ appId: "notes" }),
    expect.anything(),
    ["notifications"],
  )
  expect(gateway.install).toHaveBeenCalledWith(
    expect.anything(),
    expect.any(String),
    "req",
    { turnedOff: ["chats.read", "chats.read.everywhere"], mountedSidebar: true },
  )
  expect(gateway.setPermission).not.toHaveBeenCalled()
  expect(gateway.setMounted).not.toHaveBeenCalled()
})

it("[PLUGIN-013|unit|unset-not-opened] offers no Open or Pin for an app whose setup didn't finish, only Uninstall", async () => {
  const gateway = keeping()
  gateway.installed_.set("notes", {
    appId: "notes",
    packageVersion: "1.0.0",
    digest: DIGEST,
    views: [wholeAppView],
    commands: [],
    setup: { step: "row", trust: "local" },
  })
  gateway.installed_.set("maps", {
    appId: "maps",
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
  expect(notes?.textContent).toContain("Setup didn’t finish")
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
    appId: "notes",
    packageVersion: "1.0.0",
    digest: DIGEST,
    views: [wholeAppView],
    commands: [],
  })
  updating.review = {
    requestedCapabilities: ["chats.read", "chats.change"],
    desktop: ["notifications", "tray"],
    digest: "b".repeat(64),
  }
  updating.turnedOff = ["chats.change"]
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
    "Local app · not checked by Nessa",
  )
  const switched = (name: string) =>
    document
      .querySelector(`[data-setup-ask="${name}"] [role="switch"]`)
      ?.getAttribute("aria-checked")
  expect(switched("chats.read")).toBe("true")
  expect(switched("chats.change")).toBe("false")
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
    turnedOff: ["chats.change"],
  })
  expect(host.acceptAppSetup).toHaveBeenCalledWith(
    expect.objectContaining({ appId: "notes", digest: "b".repeat(64) }),
    expect.anything(),
    ["tray"],
  )
  expect(gateway.install).not.toHaveBeenCalled()
})

it("installs a version on its check alone with no sheet, keeping this computer's grants", async () => {
  const gateway = keeping()
  gateway.installed_.set("notes", {
    appId: "notes",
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
    expect.objectContaining({ appId: "notes", digest: "c".repeat(64) }),
    expect.anything(),
    ["notifications"],
  )
  expect(host.openInstalledApp).toHaveBeenCalled()
})

it("[PLUGIN-005|test|wider-update-asks-again] hands two overlapping updates to this computer in the order they were made", async () => {
  const gateway = keeping()
  gateway.installed_.set("notes", {
    appId: "notes",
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
        appId: "notes",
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
    appId: "notes",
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
    appId: "notes",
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
