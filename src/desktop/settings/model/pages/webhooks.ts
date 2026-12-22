import type { SettingsPageShape } from "../settings-shape"

export const webhooksPage = {
  id: "webhooks",
  label: "Webhooks",
  scope: "agents",
  kind: "workspace",
  group: "Tools",
  tabs: [
    {
      id: "webhooks",
      label: "Webhooks",
      keywords: "webhook incoming events github linear stripe sentry hmac encrypted",
      settings: [
        {
          id: "webhooks",
          label: "Webhooks",
          detail: "Receive incoming webhook events in conversations.",
          keywords: "webhook incoming events github linear stripe sentry hmac encrypted",
        },
      ],
    },
  ],
} as const satisfies SettingsPageShape
