import { matrix, page, type Feature } from "@nessalabs/lightbox"

export default {
  title: "Settings/With sample data",
  about:
    "Settings pages fed by fixtures, so their full, waiting and failing states show.",
  widths: [1100],
} satisfies Feature

const ready = { height: 760, ready: "#settings-panel" }

export const Views = matrix(
  {
    view: [
      "integrations",
      "agents",
      "linked-devices",
      "accounts",
      "webhooks",
      "webhooks-disconnected",
      "apps",
    ],
  },
  page(({ view }) => `/settings-preview.html?view=${view}`, ready),
)

export const ClaudeRuntime = matrix(
  {
    claude: [
      "ready",
      "missing",
      "unresolved",
      "outdated",
      "blocked",
      "shadowed",
      "invalid",
      "pinned",
      "managed",
    ],
  },
  page(({ claude }) => `/settings-preview.html?view=agents&claude=${claude}`, ready),
  { name: "Claude runtime" },
)

export const AgentsOnARemoteHost = {
  render: page("/settings-preview.html?view=agents&host=studio-mini", ready),
}

export const AgentsNotListed = {
  render: page("/settings-preview.html?view=agents&listed=no", ready),
}
