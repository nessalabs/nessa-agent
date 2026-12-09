import { mcpServerInspect } from "@nessa/client"
import { createRoot } from "react-dom/client"
import "@fontsource-variable/geist"
import "@fontsource-variable/geist-mono"
import "../../styles.css"
import { ClockProvider } from "../../../clock"
import type { LinkedDevicesGateway } from "../adapters/linked-devices-gateway"
import type { McpServersGateway } from "../adapters/mcp-servers-gateway"
import SettingsSurface from "../ui/settings-surface"
import { LinkedDevicesProvider, McpServersProvider } from "../ui/settings-wiring"

const params = new URLSearchParams(window.location.search)
const view = params.get("view")

const pending = () => new Promise<never>(() => {})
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
        <SettingsSurface
          hostKind="browser"
          browserSurface
          tab={view === "linked-devices" ? "devices" : "integrations"}
          onClose={() => {}}
        />
      </LinkedDevicesProvider>
    </McpServersProvider>
  </ClockProvider>,
)
