import type { SettingsPageShape } from "../settings-shape"

export const devicesPage = {
  id: "devices",
  label: "Devices",
  scope: "general",
  kind: "device",
  group: "Account",
  tabs: [
    {
      id: "devices",
      label: "Linked devices",
      keywords: "pair phone fingerprint approve revoke native",
      settings: [
        {
          id: "linked-devices",
          label: "Linked devices",
          keywords: "pair pairing phone fingerprint approve revoke native listener",
        },
      ],
    },
  ],
} as const satisfies SettingsPageShape
