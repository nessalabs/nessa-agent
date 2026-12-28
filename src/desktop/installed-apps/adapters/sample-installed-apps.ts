import {
  appRightsStartOff,
  NessaRpcError,
  type PluginRight,
  type PluginCatalogueEntry,
  type CheckedAppPackage,
  type InstalledPlugin,
} from "@nessa/client/internal"
import sideChatHtml from "../../../../packages/nessa-client/examples/side-chat/index.html?raw"
import sideChatManifest from "../../../../packages/nessa-client/examples/side-chat/manifest.json?raw"
import studentHtml from "../../../../packages/nessa-client/examples/student-workspace/index.html?raw"
import studentManifest from "../../../../packages/nessa-client/examples/student-workspace/manifest.json?raw"
import ownNewTabHtml from "./sample-own-new-tab.html?raw"
import type { InstalledAppsGateway } from "./installed-apps-gateway"
import { offAfter } from "../model/setup-sheet"
import { wholeAppView, type DeclaredView } from "../model/app-views"

function utf8Base64(text: string): string {
  const bytes = new TextEncoder().encode(text)
  let binary = ""
  for (let i = 0; i < bytes.length; i++) binary += String.fromCharCode(bytes[i] ?? 0)
  return btoa(binary)
}

async function sha256Hex(text: string): Promise<string> {
  const bytes = new TextEncoder().encode(text)
  const digest = await crypto.subtle.digest("SHA-256", bytes)
  return [...new Uint8Array(digest)]
    .map((byte) => byte.toString(16).padStart(2, "0"))
    .join("")
}

const labHtml =
  "<!doctype html><title>Lab notes</title><h1>Lab notes</h1><p>No experiments yet.</p>" +
  `<button onclick="nessa.pick({ kind: 'folder', asks: 'Where are your notes?' })">Choose a folder</button> ` +
  `<button onclick="nessa.pick({ kind: 'model' })">Choose a model</button>`

const labViews: readonly DeclaredView[] = [
  { id: "main", title: "Lab notes", places: ["sidebar", "pane"], opens: "here" },
  {
    id: "results",
    title: "Results of the spring term experiments",
    places: ["pane"],
    opens: "beside",
  },
  { id: "bench", title: "Bench", places: ["focus"], opens: "here" },
]

const labCommands: InstalledPlugin["commands"] = [
  { id: "note", title: "Add to lab notes", on: ["session"], view: "main" },
  { id: "compare", title: "Compare with results", on: ["session"], view: "results" },
]

const ownNewTabViews: readonly DeclaredView[] = [
  { id: "home", title: "Student workspace", places: ["sidebar"], opens: "here" },
  { id: "new", title: "New", places: ["newTab"], opens: "here" },
]

async function pageManifest(
  appId: string,
  html: string,
  views?: readonly DeclaredView[],
  requestedCapabilities: readonly PluginRight[] = ["artifacts.change", "window.change"],
): Promise<string> {
  return JSON.stringify({
    schemaVersion: 1,
    appId,
    packageVersion: "0.4.2",
    entrypoint: "index.html",
    icon: null,
    requestedCapabilities,
    ...(views ? { views } : {}),
    assets: [
      {
        path: "index.html",
        sizeBytes: new TextEncoder().encode(html).length,
        sha256: await sha256Hex(html),
      },
    ],
  })
}

const STUDENT = "student-workspace"
const OLD_DIGEST = "0".repeat(64)
const LAB = "lab-notes"
const SIDE_CHAT = "side-chat"

const commandsOf: ReadonlyMap<string, InstalledPlugin["commands"]> = new Map([
  [LAB, labCommands],
  [
    SIDE_CHAT,
    (JSON.parse(sideChatManifest) as Pick<InstalledPlugin, "commands">).commands,
  ],
])

async function buildPackage(manifest: string, html: string): Promise<CheckedAppPackage> {
  const parsed = JSON.parse(manifest) as {
    appId: string
    packageVersion: string
    entrypoint: string
    requestedCapabilities: PluginRight[]
    assets: readonly unknown[]
    views?: InstalledPlugin["views"]
  }
  const digest = await sha256Hex(manifest)
  return {
    package: {
      manifest: utf8Base64(manifest),
      assets: [{ path: parsed.entrypoint, bytes: utf8Base64(html) }],
    },
    review: {
      pluginId: parsed.appId,
      packageVersion: parsed.packageVersion,
      entrypoint: parsed.entrypoint,
      assetCount: parsed.assets.length,
      digest,
      requestedCapabilities: parsed.requestedCapabilities,
      desktop: [],
      views: parsed.views ?? [wholeAppView],
      trust: "local",
      tools: [],
    },
  }
}

export async function samplePage(
  appId: string,
  html: string,
): Promise<CheckedAppPackage> {
  return buildPackage(await pageManifest(appId, html), html)
}

export function sampleInstalledApps({
  installed: before = [STUDENT],
  pinned = before,
  unfinished = [],
  outdated = [],
  projects = {},
  ownNewTab = false,
}: {
  readonly installed?: readonly string[]
  readonly pinned?: readonly string[]
  readonly unfinished?: readonly string[]
  readonly outdated?: readonly string[]
  readonly projects?: Readonly<Record<string, string>>
  readonly ownNewTab?: boolean
} = {}): InstalledAppsGateway {
  const installed = new Set(before)
  const mounted = new Set(pinned)
  const turnedOff = new Map<string, readonly PluginRight[]>([
    [LAB, ["sessions.change.everywhere"]],
  ])
  const old = new Set(outdated)
  let cached: Promise<ReadonlyMap<string, CheckedAppPackage>> | undefined
  const packages = () =>
    (cached ??= Promise.all([
      ownNewTab
        ? pageManifest(STUDENT, ownNewTabHtml, ownNewTabViews, [
            "sessions.change",
            "window.change",
          ]).then((manifest) => buildPackage(manifest, ownNewTabHtml))
        : buildPackage(studentManifest, studentHtml),
      pageManifest(LAB, labHtml, labViews, [
        "artifacts.change",
        "window.change",
        "sessions.change.everywhere",
      ]).then((manifest) => buildPackage(manifest, labHtml)),
      ...(before.includes(SIDE_CHAT)
        ? [buildPackage(sideChatManifest, sideChatHtml)]
        : []),
    ]).then((built) => new Map(built.map((each) => [each.review.pluginId, each]))))
  const packageOf = async (appId: string): Promise<CheckedAppPackage> => {
    const found = (await packages()).get(appId)
    if (!found) throw new NessaRpcError("plugin_not_installed", "App is not installed")
    return found
  }
  const studentPackage = () => packageOf(STUDENT)
  const installedPackage = async (appId: string) => {
    if (!installed.has(appId))
      throw new NessaRpcError("plugin_not_installed", "App is not installed")
    return packageOf(appId)
  }
  const listed = async (appId: string): Promise<InstalledPlugin> => {
    const { review } = await packageOf(appId)
    const project = Object.hasOwn(projects, appId) ? projects[appId] : undefined
    return {
      pluginId: appId,
      packageVersion: old.has(appId) ? "0.0.9" : review.packageVersion,
      digest: old.has(appId) ? OLD_DIGEST : review.digest,
      views: review.views,
      commands: commandsOf.get(appId) ?? [],
      ...(outdated.includes(appId)
        ? { setup: { step: "live" as const, trust: "nessa" as const } }
        : {}),
      ...(project === undefined
        ? {}
        : {
            keepsSessions: true as const,
            setup: { step: "live" as const, trust: "nessa" as const, projectId: project },
          }),
      ...(mounted.has(appId) ? { mountedSidebar: true as const } : {}),
      ...(unfinished.includes(appId)
        ? { setup: { step: "row" as const, trust: "nessa" as const } }
        : {}),
    }
  }
  const offered = async (): Promise<readonly PluginCatalogueEntry[]> =>
    [...(await packages()).values()]
      .filter(({ review }) => !installed.has(review.pluginId) || old.has(review.pluginId))
      .map(({ review }) => ({
        pluginId: review.pluginId,
        name: review.pluginId === STUDENT ? "Student workspace" : review.pluginId,
        packageVersion: review.packageVersion,
        digest: review.digest,
        ...(review.pluginId === STUDENT
          ? {
              description:
                "Courses, deadlines and study cards in one place, with an agent to help on any course.",
            }
          : {}),
        trust: review.pluginId === STUDENT ? "nessa" : "team",
        ...(old.has(review.pluginId) ? { replaces: OLD_DIGEST } : {}),
        requestedCapabilities: review.requestedCapabilities,
        desktop: review.desktop,
      }))

  return {
    pageStarter: async () => studentPackage(),
    review: async (pkg) => {
      const found = [...(await packages()).values()].find(
        (each) => each.package.manifest === pkg.manifest,
      )
      if (!found) throw new NessaRpcError("plugin_package_invalid", "Not a sample app")
      return found.review
    },
    install: async (_pkg, reviewedDigest, _requestId, setup) => {
      const app = [...(await packages()).values()].find(
        ({ review }) => review.digest === reviewedDigest,
      )
      if (!app) throw new NessaRpcError("plugin_review_stale", "App changed after review")
      installed.add(app.review.pluginId)
      turnedOff.set(
        app.review.pluginId,
        setup.turnedOff ??
          app.review.requestedCapabilities.filter((right) =>
            appRightsStartOff.includes(right),
          ),
      )
      return listed(app.review.pluginId)
    },
    update: async (pkg) => {
      const app = [...(await packages()).values()].find(
        (each) => each.package.manifest === pkg.manifest,
      )
      if (!app) throw new NessaRpcError("plugin_not_installed", "App is not installed")
      old.delete(app.review.pluginId)
      return {
        kind: "updated",
        app: await listed(app.review.pluginId),
        review: app.review,
      }
    },
    installed: async () =>
      Promise.all(
        [...installed].sort().map(async (appId) => ({
          ...(await listed(appId)),
          conversations: 0,
          running: 0,
        })),
      ),
    read: async (appId) => installedPackage(appId),
    catalogue: offered,
    catalogueRead: async (appId, digest) => {
      const entry = (await offered()).find(
        (each) => each.pluginId === appId && each.digest === digest,
      )
      if (!entry) throw new NessaRpcError("plugin_not_installed", "App is not offered")
      const found = await packageOf(appId)
      return { ...found, review: { ...found.review, trust: entry.trust } }
    },
    uninstall: async (appId) => {
      await installedPackage(appId)
      installed.delete(appId)
      mounted.delete(appId)
      turnedOff.delete(appId)
    },
    setMounted: async (appId, sidebar) => {
      await installedPackage(appId)
      if (sidebar) mounted.add(appId)
      else mounted.delete(appId)
      return listed(appId)
    },
    permissions: async (appId) => ({
      requested: (await installedPackage(appId)).review.requestedCapabilities,
      turnedOff: [...(turnedOff.get(appId) ?? [])],
    }),
    setPermission: async (appId, permission, on) => {
      const { review } = await installedPackage(appId)
      if (!review.requestedCapabilities.includes(permission))
        throw new NessaRpcError(
          "plugin_permission_not_requested",
          "App did not ask for that permission",
        )
      const off = offAfter(
        review.requestedCapabilities,
        turnedOff.get(appId) ?? [],
        permission,
        on,
      )
      turnedOff.set(appId, off)
      return off
    },
    issueCredential: async () => {
      throw new NessaRpcError("plugin_requests_nothing", "App requests no capabilities")
    },
    revokeCredentials: async () => 0,
    stop: async () => 0,
  }
}
