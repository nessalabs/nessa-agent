import {
  NessaRpcError,
  type AppCapability,
  type AppCatalogueEntry,
  type CheckedAppPackage,
  type InstalledApp,
} from "@nessa/client"
import studentHtml from "../../../../packages/nessa-client/examples/student-workspace/index.html?raw"
import studentManifest from "../../../../packages/nessa-client/examples/student-workspace/manifest.json?raw"
import type { InstalledAppsGateway } from "./installed-apps-gateway"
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
  "<!doctype html><title>Lab notes</title><h1>Lab notes</h1><p>No experiments yet.</p>"

const labViews: readonly DeclaredView[] = [
  { id: "main", title: "Lab notes", places: ["sidebar", "pane"], opens: "here" },
  {
    id: "results",
    title: "Results of the spring term experiments",
    places: ["pane"],
    opens: "beside",
  },
]

async function pageManifest(
  appId: string,
  html: string,
  views?: readonly DeclaredView[],
): Promise<string> {
  return JSON.stringify({
    schemaVersion: 1,
    appId,
    packageVersion: "0.4.2",
    entrypoint: "index.html",
    icon: null,
    requestedCapabilities: ["artifacts", "tabs"],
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
const LAB = "lab-notes"

async function buildPackage(manifest: string, html: string): Promise<CheckedAppPackage> {
  const parsed = JSON.parse(manifest) as {
    appId: string
    packageVersion: string
    entrypoint: string
    requestedCapabilities: AppCapability[]
    assets: readonly unknown[]
    views?: InstalledApp["views"]
  }
  const digest = await sha256Hex(manifest)
  return {
    package: {
      manifest: utf8Base64(manifest),
      assets: [{ path: parsed.entrypoint, bytes: utf8Base64(html) }],
    },
    review: {
      appId: parsed.appId,
      packageVersion: parsed.packageVersion,
      entrypoint: parsed.entrypoint,
      assetCount: parsed.assets.length,
      digest,
      requestedCapabilities: parsed.requestedCapabilities,
      desktop: [],
      views: parsed.views ?? [wholeAppView],
      trust: "local",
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
}: {
  readonly installed?: readonly string[]
  readonly pinned?: readonly string[]
  readonly unfinished?: readonly string[]
} = {}): InstalledAppsGateway {
  const installed = new Set(before)
  const turnedOff = new Map<string, Set<AppCapability>>()
  const offOf = (appId: string) => turnedOff.get(appId) ?? new Set<AppCapability>()
  const mounted = new Set(pinned)
  let cached: Promise<ReadonlyMap<string, CheckedAppPackage>> | undefined
  const packages = () =>
    (cached ??= Promise.all([
      buildPackage(studentManifest, studentHtml),
      pageManifest(LAB, labHtml, labViews).then((manifest) =>
        buildPackage(manifest, labHtml),
      ),
    ]).then((built) => new Map(built.map((each) => [each.review.appId, each]))))
  const packageOf = async (appId: string): Promise<CheckedAppPackage> => {
    const found = (await packages()).get(appId)
    if (!found) throw new NessaRpcError("app_not_installed", "App is not installed")
    return found
  }
  const studentPackage = () => packageOf(STUDENT)
  const installedPackage = async (appId: string) => {
    if (!installed.has(appId))
      throw new NessaRpcError("app_not_installed", "App is not installed")
    return packageOf(appId)
  }
  const listed = async (appId: string): Promise<InstalledApp> => {
    const { review } = await packageOf(appId)
    return {
      appId,
      packageVersion: review.packageVersion,
      digest: review.digest,
      views: review.views,
      ...(mounted.has(appId) ? { mountedSidebar: true as const } : {}),
      ...(unfinished.includes(appId)
        ? { setup: { step: "row" as const, trust: "nessa" as const } }
        : {}),
    }
  }
  const offered = async (): Promise<readonly AppCatalogueEntry[]> =>
    [...(await packages()).values()]
      .filter(({ review }) => !installed.has(review.appId))
      .map(({ review }) => ({
        appId: review.appId,
        name: review.appId === STUDENT ? "Student workspace" : review.appId,
        packageVersion: review.packageVersion,
        digest: review.digest,
        ...(review.appId === STUDENT
          ? {
              description:
                "Courses, deadlines and study cards in one place, with an agent to help on any course.",
            }
          : {}),
        trust: review.appId === STUDENT ? "nessa" : "team",
        requestedCapabilities: review.requestedCapabilities,
        desktop: review.desktop,
      }))

  return {
    pageStarter: async () => studentPackage(),
    review: async (pkg) => {
      const found = [...(await packages()).values()].find(
        (each) => each.package.manifest === pkg.manifest,
      )
      if (!found) throw new NessaRpcError("app_package_invalid", "Not a sample app")
      return found.review
    },
    install: async (_pkg, reviewedDigest) => {
      const app = [...(await packages()).values()].find(
        ({ review }) => review.digest === reviewedDigest,
      )
      if (!app) throw new NessaRpcError("app_review_stale", "App changed after review")
      installed.add(app.review.appId)
      return listed(app.review.appId)
    },
    update: async (pkg) => {
      const app = [...(await packages()).values()].find(
        (each) => each.package.manifest === pkg.manifest,
      )
      if (!app) throw new NessaRpcError("app_not_installed", "App is not installed")
      return { kind: "updated", app: await listed(app.review.appId), review: app.review }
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
        (each) => each.appId === appId && each.digest === digest,
      )
      if (!entry) throw new NessaRpcError("app_not_installed", "App is not offered")
      const found = await packageOf(appId)
      return { ...found, review: { ...found.review, trust: entry.trust } }
    },
    uninstall: async (appId) => {
      await installedPackage(appId)
      installed.delete(appId)
      turnedOff.delete(appId)
      mounted.delete(appId)
    },
    setMounted: async (appId, sidebar) => {
      await installedPackage(appId)
      if (sidebar) mounted.add(appId)
      else mounted.delete(appId)
      return listed(appId)
    },
    permissions: async (appId) => ({
      requested: (await installedPackage(appId)).review.requestedCapabilities,
      turnedOff: [...offOf(appId)],
    }),
    setPermission: async (appId, permission, on) => {
      await installedPackage(appId)
      const off = offOf(appId)
      if (on) off.delete(permission)
      else off.add(permission)
      turnedOff.set(appId, off)
      return [...off]
    },
    issueCredential: async () => {
      throw new NessaRpcError("app_requests_nothing", "App requests no capabilities")
    },
    revokeCredentials: async () => 0,
    stop: async () => 0,
  }
}
