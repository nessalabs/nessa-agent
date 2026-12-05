import type {
  AgentsApi,
  AttachmentApi,
  AuthApi,
  CredentialApi,
  GithubApi,
  McpAppsApi,
  McpServersApi,
  PairingApi,
  RemoteApi,
  VoiceApi,
} from "@nessa/client"
import { NessaRpcError } from "@nessa/client"
import * as React from "react"
import { createRoot } from "react-dom/client"
import { Provider } from "react-redux"
import { ClockProvider, monotonicElapsed } from "../../../../src/clock"
import { createDesktopDependencies } from "../../../../src/desktop/dependencies"
import { GatewayRegistryProvider } from "../../../../src/desktop/settings"
import { makeDesktopStore } from "../../../../src/desktop/store"
import { DesktopIconFamilyProvider } from "../../../../src/desktop/ui/icons"
import { DesktopWindow } from "../../../../src/desktop/ui/desktop-window"
import { WidgetRegistryProvider } from "../../../../src/desktop/widgets"
import {
  followWorkspace,
  loadWorkspace,
  type RemoteClient,
  type SshForwardView,
  type SshRegistration,
} from "../../../../src/desktop/workspace"
import { fakeGateway } from "../../../../src/desktop/workspace/adapters/gateway/fake-gateway"

import "@fontsource-variable/geist"
import "@fontsource-variable/geist-mono"
import "../../../../src/desktop/styles.css"

const state = new URLSearchParams(location.search).get("state") ?? "list"
localStorage.setItem(
  "nessa.desktop.app-mode",
  JSON.stringify({ mode: "advanced", picks: {} }),
)

const hosts: Record<
  string,
  { readonly resolves?: string; readonly added?: SshRegistration }
> = {
  lab: {
    resolves: "lab.example.com",
    added: {
      id: "r1",
      sshAlias: "lab",
      gatewayId: "gw-lab",
      buildVersion: "0.2.2",
      localPort: 51201,
    },
  },
  "build-box": {
    resolves: "10.0.0.7",
    added: {
      id: "r2",
      sshAlias: "build-box",
      gatewayId: "gw-build",
      buildVersion: "0.2.1",
      localPort: 51202,
    },
  },
  gpu: {
    resolves: "gpu.internal",
    added: {
      id: "r3",
      sshAlias: "gpu",
      gatewayId: "gw-gpu",
      buildVersion: "0.2.2",
      localPort: 51203,
    },
  },
  "old-vm": {
    resolves: "192.168.1.40",
    added: {
      id: "r4",
      sshAlias: "old-vm",
      gatewayId: "gw-old",
      buildVersion: "0.2.2",
      localPort: 51204,
    },
  },
  staging: { resolves: "deploy@staging.example.com" },
  pi: { resolves: "pi.local" },
}

const shown: Record<string, readonly string[]> = {
  list: ["lab", "build-box", "gpu", "old-vm", "staging", "pi"],
  busy: ["lab", "build-box", "staging", "pi"],
  refused: ["lab", "build-box"],
  empty: [],
}
const names = shown[state] ?? shown.list
const registered = names.flatMap((name) => (hosts[name].added ? [hosts[name].added] : []))
const phases: Record<string, Partial<SshForwardView>> = {
  "gw-gpu": { phase: "needsAuth" },
  "gw-old": { phase: "unreachable", fails: 5 },
  ...(state === "refused" ? { "gw-build": { phase: "backoff" } } : {}),
}
const views = registered.map((each): SshForwardView => ({
  forward: 1,
  seq: 1,
  gatewayId: each.gatewayId,
  sshAlias: each.sshAlias,
  port: each.localPort,
  phase: "up",
  generation: 1,
  fails: 0,
  detail: null,
  ...phases[each.gatewayId],
}))

const never = new Promise<never>(() => {})
const local = fakeGateway()
const remote: RemoteApi = {
  list: async () => ({ items: registered.map((each) => ({ ...each, addedAt: 0 })) }),
  credential: async (id) => `credential-${id}`,
  remove: async () => never,
}
const client = Object.assign(local.client, {
  productSession: { gatewayId: "gw-mac", buildVersion: "0.2.2" },
  remote,
  mcpApps: {} as McpAppsApi,
  mcpServers: {} as McpServersApi,
  pairing: {} as PairingApi,
  credentials: {} as CredentialApi,
  auth: {} as AuthApi,
  github: {} as GithubApi,
  voice: {} as VoiceApi,
  vault: {} as import("@nessa/client").VaultApi,
  devices: {} as import("@nessa/client").DevicesApi,
  // Settings › Teams is not opened here.
  groups: {} as import("@nessa/client").GroupApi,
  people: {} as import("@nessa/client").PeopleApi,
  shares: {} as import("@nessa/client").ShareApi,
  org: {} as import("@nessa/client").OrgApi,
  issues: {} as import("@nessa/client").IssueApi,
  agents: {} as AgentsApi,
  attachments: {} as AttachmentApi,
})

const refusedAt = state === "refused" ? "gw-lab" : undefined
const dependencies = createDesktopDependencies({
  gateway: () => Promise.resolve(client),
  apps: { sandbox: undefined, platform: "web" },
  connectRemote: async ({ url }) => {
    const port = Number(new URL(url).port)
    const host = registered.find((each) => each.localPort === port)
    if (!host) throw new Error("nothing listens there")
    const forward = views.find((each) => each.gatewayId === host.gatewayId)
    if (forward?.phase !== "up") return never
    if (refusedAt === host.gatewayId)
      throw new NessaRpcError("unauthorized", "unknown credential")
    return Object.assign(fakeGateway().client, {
      productSession: { gatewayId: host.gatewayId },
    }) as unknown as RemoteClient
  },
  sshHostOps: {
    forwards: {
      hold: async (wanted) =>
        views.filter((each) => wanted.some((host) => host.gatewayId === each.gatewayId)),
      retry: async () => {},
      onChanged: async () => () => {},
    },
    run: async (action, alias) => {
      if (action === "list")
        return {
          ok: true,
          hosts: names.map((name) => ({ name, resolves: hosts[name].resolves })),
        }
      if (alias === "pi")
        return {
          ok: false,
          refusal: "unsupported_libc",
          detail: "this machine runs musl, Nessa needs glibc 2.28 or newer",
        }
      return never
    },
    open: async () => {},
  },
})
const store = makeDesktopStore(dependencies)
store.dispatch(followWorkspace())
void store.dispatch(loadWorkspace())
void dependencies.sshHosts?.sync()

const rootElement = document.getElementById("root")
if (!rootElement) throw new Error("missing #root")
createRoot(rootElement).render(
  <React.StrictMode>
    <Provider store={store}>
      <WidgetRegistryProvider registry={dependencies.widgets}>
        <ClockProvider now={dependencies.now} elapsed={monotonicElapsed()}>
          <DesktopIconFamilyProvider>
            <GatewayRegistryProvider
              registry={dependencies.gatewayRegistry}
              sshHosts={dependencies.sshHosts}
            >
              <DesktopWindow hostKind="browser" browserSurface inspectable={false} />
            </GatewayRegistryProvider>
          </DesktopIconFamilyProvider>
        </ClockProvider>
      </WidgetRegistryProvider>
    </Provider>
  </React.StrictMode>,
)

Object.assign(window, {
  __sshHosts: {
    press: (
      button: Parameters<NonNullable<typeof dependencies.sshHosts>["press"]>[0],
      alias: string,
    ) => void dependencies.sshHosts?.press(button, alias),
  },
})
