import type { SettingsPageShape } from "../settings-shape"

export const gatewaysPage = {
  id: "gateways",
  label: "Gateways",
  scope: "agents",
  kind: "workspace",
  group: "Tools",
  tabs: [
    {
      id: "gateways",
      label: "Gateways",
      keywords: "remote server cloud box devbox wss connect multi gateway ssh",
      settings: [
        {
          id: "gateways",
          label: "Gateways",
          detail: "Connect remote or cloud gateways.",
          keywords: "remote server cloud box devbox wss connect multi gateway",
        },
      ],
    },
  ],
} as const satisfies SettingsPageShape
