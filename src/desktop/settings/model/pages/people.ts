import type { SettingsPageShape } from "../settings-shape"

export const peoplePage = {
  id: "people",
  label: "People",
  scope: "teams",
  kind: "workspace",
  group: "Organization",
  tabs: [
    {
      id: "people",
      label: "People",
      keywords: "people members invite teammate admin directory",
      settings: [],
    },
  ],
} as const satisfies SettingsPageShape
