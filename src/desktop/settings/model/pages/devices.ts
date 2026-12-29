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
      label: "Devices",
      keywords:
        "add device machine computer ssh server hub gateway remote cloud box devbox address wss connect",
      settings: [
        {
          id: "linked-devices",
          label: "Phones",
          keywords:
            "linked device pair pairing phone fingerprint approve revoke native listener",
        },
      ],
    },
  ],
} as const satisfies SettingsPageShape
