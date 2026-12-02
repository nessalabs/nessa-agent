/** The production How agents talk control over an in-memory gateway, its coordinator on Your own. */
import { createRoot } from "react-dom/client"
import type { ReplyStyles } from "@nessa/client"
import type { ReplyStyleGateway } from "../../../../src/desktop/settings/adapters/reply-style-gateway"
import { ReplyStyleControl } from "../../../../src/desktop/settings/ui/reply-style-control"
import "@fontsource-variable/geist"
import "../../../../src/desktop/styles.css"
import "../../../../src/desktop/settings/ui/settings.css"

const custom = { mode: "custom", text: "be direct" } as const
const styles: ReplyStyles = {
  nessa: { coordinator: custom },
  effective: { coordinator: custom, thread: { mode: "plain" } },
}
const gateway: ReplyStyleGateway = {
  read: async () => styles,
  set: async () => styles,
}

createRoot(document.getElementById("root")!).render(
  <div
    data-surface
    data-style-writer-fixture
    style={{
      position: "fixed",
      inset: 0,
      padding: 40,
      background: "var(--background)",
      color: "var(--foreground)",
    }}
  >
    <ReplyStyleControl gateway={gateway} />
  </div>,
)
