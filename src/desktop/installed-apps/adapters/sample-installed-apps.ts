import {
  NessaRpcError,
  type AppCapability,
  type CheckedAppPackage,
  type InstalledApp,
} from "@nessa/client"
import studentHtml from "../../../../packages/nessa-client/examples/student-workspace/index.html?raw"
import studentManifest from "../../../../packages/nessa-client/examples/student-workspace/manifest.json?raw"
import type { InstalledAppsGateway } from "./installed-apps-gateway"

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

async function buildStudentPackage(): Promise<CheckedAppPackage> {
  const parsed = JSON.parse(studentManifest) as {
    appId: string
    packageVersion: string
    entrypoint: string
    requestedCapabilities: AppCapability[]
    assets: readonly unknown[]
  }
  const digest = await sha256Hex(studentManifest)
  return {
    package: {
      manifest: utf8Base64(studentManifest),
      assets: [{ path: parsed.entrypoint, bytes: utf8Base64(studentHtml) }],
    },
    review: {
      appId: parsed.appId,
      packageVersion: parsed.packageVersion,
      entrypoint: parsed.entrypoint,
      assetCount: parsed.assets.length,
      digest,
      requestedCapabilities: parsed.requestedCapabilities,
      desktop: [],
      trust: "local",
    },
  }
}

export function sampleInstalledApps(): InstalledAppsGateway {
  let mountedSidebar = true
  let installed = true
  let cached: Promise<CheckedAppPackage> | undefined
  const studentPackage = () => (cached ??= buildStudentPackage())

  const listed = async (sidebar: boolean): Promise<InstalledApp> => ({
    appId: "student-workspace",
    packageVersion: "0.1.0",
    digest: (await studentPackage()).review.digest,
    ...(sidebar ? { mountedSidebar: true as const } : {}),
  })
  const list = async (): Promise<readonly InstalledApp[]> =>
    installed ? [{ ...(await listed(mountedSidebar)), conversations: 0, running: 0 }] : []

  return {
    starter: async () => studentPackage(),
    pageStarter: async () => studentPackage(),
    review: async () => (await studentPackage()).review,
    install: async () => {
      installed = true
      return listed(mountedSidebar)
    },
    update: async () => {
      const checked = await studentPackage()
      return {
        kind: "updated",
        app: await listed(mountedSidebar),
        review: checked.review,
      }
    },
    installed: async () => list(),
    read: async (appId) => {
      if (!installed || appId !== "student-workspace") {
        throw new NessaRpcError("app_not_installed", "App is not installed")
      }
      return studentPackage()
    },
    uninstall: async (appId) => {
      if (!installed || appId !== "student-workspace") {
        throw new NessaRpcError("app_not_installed", "App is not installed")
      }
      installed = false
      mountedSidebar = false
    },
    setMounted: async (appId, sidebar) => {
      if (!installed || appId !== "student-workspace") {
        throw new NessaRpcError("app_not_installed", "App is not installed")
      }
      mountedSidebar = sidebar
      return listed(sidebar)
    },
    setPermission: async () => {
      throw new NessaRpcError("app_requests_nothing", "App requests no capabilities")
    },
    issueCredential: async () => {
      throw new NessaRpcError("app_requests_nothing", "App requests no capabilities")
    },
    revokeCredentials: async () => 0,
    stop: async () => 0,
  }
}
