import type { SettingsPageShape } from "../settings-shape"

export const enterprisePage = {
  id: "enterprise",
  label: "Company",
  scope: "teams",
  kind: "workspace",
  group: "Team",
  tabs: [
    {
      id: "enterprise",
      label: "Company",
      keywords: "enterprise organizations organization company companies",
      settings: [
        {
          id: "enterprise",
          label: "Company",
          keywords: "enterprise organizations company",
        },
      ],
    },
  ],
} as const satisfies SettingsPageShape
