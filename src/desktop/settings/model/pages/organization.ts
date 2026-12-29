import type { SettingsPageShape } from "../settings-shape"

export const organizationPage = {
  id: "organization",
  label: "Details",
  scope: "teams",
  kind: "workspace",
  group: "Team",
  tabs: [
    {
      id: "organization",
      label: "Details",
      keywords:
        "team organization company model keys api key profiles agents owns shared",
      settings: [],
    },
  ],
} as const satisfies SettingsPageShape
