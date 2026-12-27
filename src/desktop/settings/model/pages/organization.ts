import type { SettingsPageShape } from "../settings-shape"

export const organizationPage = {
  id: "organization",
  label: "Organization",
  scope: "teams",
  kind: "workspace",
  group: "Organization",
  tabs: [
    {
      id: "organization",
      label: "Organization",
      keywords: "organization company model keys api key profiles agents owns shared",
      settings: [],
    },
  ],
} as const satisfies SettingsPageShape
