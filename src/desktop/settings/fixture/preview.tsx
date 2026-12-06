import { mcpServerInspect } from "@nessa/client"
import { createRoot } from "react-dom/client"
import "@fontsource-variable/geist"
import "@fontsource-variable/geist-mono"
import "../../styles.css"
import { ClockProvider } from "../../../clock"
import type { McpServersGateway } from "../adapters/mcp-servers-gateway"
import SettingsSurface from "../ui/settings-surface"
import { McpServersProvider } from "../ui/settings-wiring"

// Hold the gateway's list in flight for the Settings loading screen.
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

createRoot(document.getElementById("root") as HTMLElement).render(
  <ClockProvider now={() => 0} elapsed={() => 0}>
    <McpServersProvider gateway={gateway}>
      <SettingsSurface
        hostKind="browser"
        browserSurface
        tab="integrations"
        onClose={() => {}}
      />
    </McpServersProvider>
  </ClockProvider>,
)
