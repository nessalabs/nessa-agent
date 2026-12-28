import type { SettingsPageShape } from "../settings-shape"

export const teamsPage = {
  id: "teams",
  label: "Teams",
  scope: "teams",
  kind: "workspace",
  group: "Organization",
  tabs: [
    {
      id: "teams",
      label: "All teams",
      keywords: "team teams group groups people members owner owns organization",
      settings: [
        {
          id: "teams",
          label: "Teams",
          keywords: "team group people members owner organization",
        },
      ],
    },
  ],
} as const satisfies SettingsPageShape
