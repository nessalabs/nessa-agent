import type { SettingsPageShape } from "../settings-shape"

export const teamsPage = {
  id: "teams",
  label: "Groups",
  scope: "teams",
  kind: "workspace",
  group: "Team",
  tabs: [
    {
      id: "teams",
      label: "Groups",
      keywords: "team teams group groups people members owner owns organization",
      settings: [
        {
          id: "teams",
          label: "Groups",
          keywords: "team group people members owner organization",
        },
      ],
    },
  ],
} as const satisfies SettingsPageShape
