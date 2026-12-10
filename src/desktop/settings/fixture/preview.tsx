import { mcpServerInspect } from "@nessa/client"
import { createRoot } from "react-dom/client"
import "@fontsource-variable/geist"
import "@fontsource-variable/geist-mono"
import "../../styles.css"
import { ClockProvider } from "../../../clock"
import type { LinkedDevicesGateway } from "../adapters/linked-devices-gateway"
import type { McpServersGateway } from "../adapters/mcp-servers-gateway"
import type { NessaCloudGateway } from "../adapters/nessa-cloud-gateway"
import type { NessaCloudWebhooksGateway } from "../adapters/nessa-cloud-webhooks-gateway"
import type { OutsideKeysGateway } from "../../installed-apps/adapters/outside-keys-gateway"
import { InstalledAppsProvider } from "../../installed-apps/ui/installed-apps-context"
import type { VoiceKeyGateway } from "../../voice/adapters/voice-gateway"
import SettingsSurface from "../ui/settings-surface"
import { AgentRuntimesFixture } from "./agent-runtimes-fixture"
import {
  LinkedDevicesProvider,
  McpServersProvider,
  NessaCloudProvider,
  NessaCloudWebhooksProvider,
  VoiceKeyProvider,
} from "../ui/settings-wiring"

const params = new URLSearchParams(window.location.search)
const view = params.get("view")

const pending = () => new Promise<never>(() => {})
const nessaCloudFixture: NessaCloudGateway = {
  pollMs: 2000,
  read: async () => ({ state: "disconnected" }),
  signIn: async (provider) => ({
    state: "disconnected",
    signIn: {
      state: "waiting",
      url: `https://cloud.nessalabs.ai/desktop/enroll?state=preview${provider ? `&provider=${provider}` : ""}`,
      ...(provider ? { provider } : {}),
    },
  }),
  cancelSignIn: async () => ({ state: "disconnected" }),
  disconnect: async () => ({ state: "disconnected" }),
  open: () => {},
}
const webhooksFixture: NessaCloudWebhooksGateway = {
  list: async () => ({
    state: "connected",
    streamState: "live",
    hooks: [
      {
        hookId: "whk_preview_github",
        label: "GitHub PR alerts",
        provider: "github",
        conversationId: "11111111-1111-4111-8111-111111111111",
        url: "https://eu1.hooks.nessalabs.ai/hooks/whk_preview_github",
        createdAt: 1_750_000_000,
        deliveredCount: 4,
      },
    ],
  }),
  create: async (input) => ({
    hook: {
      hookId: "whk_preview_created",
      label: input.label,
      provider: input.provider,
      conversationId: input.conversationId,
      url: "https://eu1.hooks.nessalabs.ai/hooks/whk_preview_created",
      createdAt: 1_750_000_100,
      deliveredCount: 0,
    },
    signingSecret: "4a8b1c9d0e2f3a5b6c7d8e9f0a1b2c3d4e5f6a7b8c9d0e1f2a3b4c5d6e7f8a9b",
    signatureHeader: "x-hub-signature-256",
  }),
  revoke: async () => ({
    state: "connected",
    streamState: "idle",
    hooks: [],
  }),
  quota: async () => ({
    tier: "free",
    dailyIngestUsed: 18,
    dailyIngestLimit: 1_000,
    dailyEgressUsedBytes: 12_288,
    dailyEgressLimitBytes: 52_428_800,
    queuedEvents: 0,
    queuedEventsLimit: 250,
    queuedBytes: 0,
    queuedBytesLimit: 10_485_760,
  }),
  deadLetters: async () => ({
    items: [
      {
        id: "dl_1",
        hookId: "whk_preview_github",
        hookLabel: "GitHub PR alerts",
        provider: "github",
        seq: 5,
        receivedAt: 1_750_000_060,
        reason: "invalid_signature",
      },
    ],
  }),
  dismissDeadLetter: async () => ({ items: [] }),
}
const webhooksDisconnectedFixture: NessaCloudWebhooksGateway = {
  ...webhooksFixture,
  list: async () => ({
    state: "disconnected",
    streamState: "idle",
    hooks: [],
  }),
  deadLetters: async () => ({ items: [] }),
}
const gateway: McpServersGateway = {
  limits: { inspectDeadlineMs: mcpServerInspect.deadlineMs },
  follow(handler) {
    handler({ type: "connected" })
    return () => {}
  },
  list: pending,
  inspect: pending,
  save: pending,
  remove: pending,
  authorize: pending,
  revoke: pending,
}

const linkedGateway: LinkedDevicesGateway = {
  pollMs: 0,
  switchWaitMs: 60_000,
  follow(handler) {
    handler({ type: "connected" })
    return () => {}
  },
  read: async () => ({
    ok: true,
    value: {
      kind: "on",
      enrollments: [],
      devices: [
        { credentialId: "device-phone-1", issuedAt: 1_700_000_000, fullAccess: true },
      ],
    },
  }),
  tunnel: async () => ({
    ok: true,
    value: {
      enabled: false,
      mode: "quick",
      hasToken: false,
      ingress: "127.0.0.1:47651",
      status: "off",
    },
  }),
  setTunnel: pending,
  create: pending,
  cancel: pending,
  refresh: pending,
  approve: pending,
  deny: pending,
  status: pending,
  revoke: pending,
  setLinking: pending,
}

const lockedVoice: VoiceKeyGateway = {
  read: async () => ({ kind: "refused", sentence: "Nessa is locked.", fix: "unlock" }),
  save: pending,
  forget: pending,
}

const outsideKeysFixture: OutsideKeysGateway = {
  list: async () => [
    {
      credentialId: "preview-key",
      name: "my-dashboard",
      scope: "chats",
      issuedAt: 1_700_000_000,
    },
  ],
  make: async () => ({
    credentialId: "preview-new-key",
    secret:
      "nessa_v1.cHJldmlldy1vbmx5LW5vdC1hLXJlYWwta2V5LXByZXZpZXctb25seS1ub3QtYS1yZWFsLWtleQ.cHJldmlldy1zaWduYXR1cmUtbm90LXJlYWw",
  }),
  revoke: pending,
}

const remoteHost = params.get("host")
const runtimeHost = remoteHost
  ? ({ kind: "remote", name: remoteHost } as const)
  : ({ kind: "local", name: "this Mac" } as const)

createRoot(document.getElementById("root") as HTMLElement).render(
  <ClockProvider now={() => 1_700_086_400_000} elapsed={() => 0}>
    <AgentRuntimesFixture
      claude={params.get("claude") ?? "outdated"}
      host={runtimeHost}
      listed={params.get("listed") !== "no"}
    >
      <McpServersProvider gateway={gateway}>
        <LinkedDevicesProvider
          gateway={view === "linked-devices" ? linkedGateway : undefined}
        >
          <NessaCloudProvider
            gateway={
              view === "accounts" ||
              view === "webhooks" ||
              view === "webhooks-disconnected"
                ? nessaCloudFixture
                : undefined
            }
          >
            <VoiceKeyProvider gateway={view === "accounts" ? lockedVoice : undefined}>
              <InstalledAppsProvider
                gateway={undefined}
                outsideKeys={view === "apps" ? outsideKeysFixture : undefined}
                requestId={() => "preview-request"}
              >
                <NessaCloudWebhooksProvider
                  gateway={
                    view === "webhooks"
                      ? webhooksFixture
                      : view === "webhooks-disconnected"
                        ? webhooksDisconnectedFixture
                        : undefined
                  }
                >
                  <SettingsSurface
                    hostKind="browser"
                    browserSurface
                    tab={
                      view === "agents"
                        ? "agents"
                        : view === "linked-devices"
                          ? "devices"
                          : view === "accounts"
                            ? "accounts"
                            : view === "webhooks" || view === "webhooks-disconnected"
                              ? "webhooks"
                              : view === "apps"
                                ? "installed-apps"
                                : "integrations"
                    }
                    onClose={() => {}}
                  />
                </NessaCloudWebhooksProvider>
              </InstalledAppsProvider>
            </VoiceKeyProvider>
          </NessaCloudProvider>
        </LinkedDevicesProvider>
      </McpServersProvider>
    </AgentRuntimesFixture>
  </ClockProvider>,
)
