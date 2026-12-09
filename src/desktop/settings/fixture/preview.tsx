import { mcpServerInspect } from "@nessa/client"
import { createRoot } from "react-dom/client"
import "@fontsource-variable/geist"
import "@fontsource-variable/geist-mono"
import "../../styles.css"
import { ClockProvider } from "../../../clock"
import type { LinkedDevicesGateway } from "../adapters/linked-devices-gateway"
import type { McpServersGateway } from "../adapters/mcp-servers-gateway"
import type { NessaCloudGateway } from "../adapters/nessa-cloud-gateway"
import SettingsSurface from "../ui/settings-surface"
import {
  LinkedDevicesProvider,
  McpServersProvider,
  NessaCloudProvider,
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

createRoot(document.getElementById("root") as HTMLElement).render(
  <ClockProvider now={() => 1_700_086_400_000} elapsed={() => 0}>
    <McpServersProvider gateway={gateway}>
      <LinkedDevicesProvider
        gateway={view === "linked-devices" ? linkedGateway : undefined}
      >
        <NessaCloudProvider gateway={view === "accounts" ? nessaCloudFixture : undefined}>
          <SettingsSurface
            hostKind="browser"
            browserSurface
            tab={
              view === "linked-devices"
                ? "devices"
                : view === "accounts"
                  ? "accounts"
                  : "integrations"
            }
            onClose={() => {}}
          />
        </NessaCloudProvider>
      </LinkedDevicesProvider>
    </McpServersProvider>
  </ClockProvider>,
)
