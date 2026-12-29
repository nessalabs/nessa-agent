import type { SettingsPageShape } from "../settings-shape"

export const spacesPage = {
  id: "spaces",
  label: "Teams",
  scope: "general",
  kind: "device",
  group: "Account",
  tabs: [
    {
      id: "spaces",
      label: "Teams",
      keywords: "team teams personal organization company join invite switch",
      settings: [],
    },
  ],
} as const satisfies SettingsPageShape
