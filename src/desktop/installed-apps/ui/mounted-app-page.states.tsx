import { pickedCommands } from "../adapters/picked-commands"
import type { Feature, State } from "@nessalabs/lightbox"
import { Provider } from "react-redux"
import { NessaRpcError, type CheckedAppPackage } from "@nessa/client/internal"
import { ClipboardProvider } from "../../../conversation"
import { pageSandbox } from "../../widgets/app/adapters/dom/sandbox-origin"
import type { SandboxOrigin } from "../../widgets/app/application/ports"
import type { InstalledAppsGateway } from "../adapters/installed-apps-gateway"
import { sampleInstalledApps, samplePage } from "../adapters/sample-installed-apps"
import { fakeSource, testStore } from "../../workspace/testing"
import { InstalledAppsContext } from "./installed-apps-context"
import { unownedAppChanges } from "./use-app-changes-owner"
import { MountedAppPage } from "./mounted-app-page"
import { wholeAppView } from "../model/app-views"

export default {
  title: "Apps/Mounted app",
  about:
    "Every state of a mounted sidebar app: ready sandbox, loading, dynamic standalone refusal, digest mismatch, offline unavailable, removed, crashed, stopped for taking the keyboard, and no sandbox.",
  widths: [640, 1080],
} satisfies Feature

const fallbackSandbox: SandboxOrigin = {
  url: "https://sandbox.invalid/proxy.html",
  origin: "https://sandbox.invalid",
}

const store = testStore(fakeSource())

function liveSandbox(): SandboxOrigin {
  return pageSandbox(document) ?? fallbackSandbox
}

function toBase64(text: string): string {
  return btoa(unescape(encodeURIComponent(text)))
}

function makeFakeDynamicPackage(): CheckedAppPackage {
  const manifest = JSON.stringify({
    schemaVersion: 1,
    appId: "local-server-app",
    packageVersion: "1.0.0",
    entrypoint: "index.html",
    assets: [],
    server: { entry: "server.mjs", runtime: "node" },
  })
  return {
    package: { manifest: toBase64(manifest), assets: [] },
    review: {
      pluginId: "local-server-app",
      packageVersion: "1.0.0",
      entrypoint: "index.html",
      assetCount: 0,
      digest: "a".repeat(64),
      requestedCapabilities: [],
      desktop: [],
      views: [wholeAppView],
      trust: "local",
      server: { entry: "server.mjs", runtime: "node" },
    },
  }
}

function makeTamperedPackage(): CheckedAppPackage {
  const manifest = JSON.stringify({
    schemaVersion: 1,
    appId: "tampered-app",
    packageVersion: "1.0.0",
    entrypoint: "index.html",
    assets: [{ path: "index.html", sha256: "0".repeat(64), sizeBytes: 12 }],
  })
  return {
    package: {
      manifest: toBase64(manifest),
      assets: [{ path: "index.html", bytes: toBase64("<h1>tampered</h1>") }],
    },
    review: {
      pluginId: "tampered-app",
      packageVersion: "1.0.0",
      entrypoint: "index.html",
      assetCount: 1,
      digest: "f".repeat(64),
      requestedCapabilities: [],
      desktop: [],
      views: [wholeAppView],
      trust: "local",
    },
  }
}

function frame(
  appId: string,
  options: {
    gateway?: Partial<InstalledAppsGateway>
    sandbox?: SandboxOrigin | undefined
    installable?: boolean
    shown?: { readonly view: string; readonly place: "pane" }
  },
): State {
  return {
    render: () => (
      <div style={{ blockSize: 560, display: "flex", flexDirection: "column" }}>
        <ClipboardProvider write={(text) => navigator.clipboard.writeText(text)}>
          <InstalledAppsContext.Provider
            value={{
              gateway: options.gateway as InstalledAppsGateway | undefined,
              outsideKeys: undefined,
              sandbox: "sandbox" in options ? options.sandbox : liveSandbox(),
              appSessions: undefined,
              pickedCommands: pickedCommands(),
              installable: options.installable ?? true,
              requestId: () => "lightbox-req",
              listing: {
                kind: "ready",
                apps: [
                  {
                    pluginId: appId,
                    packageVersion: "1.0.0",
                    digest: "0".repeat(64),
                    views: [wholeAppView],
                    commands: [],
                    mountedSidebar: true,
                  },
                ],
              },
              mountedApps: [
                {
                  pluginId: appId,
                  packageVersion: "1.0.0",
                  digest: "0".repeat(64),
                  views: [wholeAppView],
                  commands: [],
                  mountedSidebar: true,
                },
              ],
              refresh: () => {},
              markChanged: () => {},
              setMounted: async () => undefined,
              setUp: async () => false,
              update: async () => false,
              showSheetIn: () => {},
              changes: unownedAppChanges,
            }}
          >
            <Provider store={store}>
              <MountedAppPage appId={appId} {...options.shown} onPressed={() => {}} />
            </Provider>
          </InstalledAppsContext.Provider>
        </ClipboardProvider>
      </div>
    ),
  }
}

export const Ready = frame("student-workspace", {
  gateway: sampleInstalledApps(),
})

export const Loading = frame("student-workspace", {
  gateway: {
    read: () => new Promise<CheckedAppPackage>(() => {}),
  },
})

export const DynamicStandaloneOnly = frame("local-server-app", {
  gateway: {
    read: async () => makeFakeDynamicPackage(),
  },
})

export const DigestMismatch = frame("tampered-app", {
  gateway: {
    read: async () => makeTamperedPackage(),
  },
})

export const Unavailable = frame("student-workspace", {
  gateway: {
    read: async () => {
      throw new Error("gateway_unreachable")
    },
  },
})

export const NotInstalled = frame("removed-app", {
  gateway: {
    read: async () => {
      throw new NessaRpcError("plugin_not_installed", "App is no longer installed")
    },
  },
})

export const ReadyInPane = frame("student-workspace", {
  gateway: sampleInstalledApps(),
  shown: { view: "main", place: "pane" },
})

export const ViewRemoved = frame("student-workspace", {
  gateway: sampleInstalledApps(),
  shown: { view: "aside", place: "pane" },
})

export const Crashed = frame("lab-notes", {
  gateway: {
    read: (appId) => samplePage(appId, '<script>location.href = "about:blank"</script>'),
  },
})

export const TookKeyboard = frame("lab-notes", {
  gateway: {
    read: (appId) =>
      samplePage(
        appId,
        "<input><script>setInterval(() => document.querySelector('input').focus(), 50)</script>",
      ),
  },
})

export const NoSandbox = frame("student-workspace", {
  gateway: sampleInstalledApps(),
  sandbox: undefined,
})
