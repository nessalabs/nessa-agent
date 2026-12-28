import type { SettingsPageShape } from "../settings-shape"

export const usagePage = {
  id: "usage",
  label: "Usage and limits",
  scope: "teams",
  kind: "workspace",
  group: "Spend",
  gate: "usage",
  tabs: [
    {
      id: "usage",
      label: "Usage and limits",
      keywords: "usage cost spend spent limit limits budget dollars tasks chats",
      gate: "usage",
      settings: [
        {
          id: "usage",
          label: "Usage and limits",
          keywords: "usage cost spend limit budget dollars",
        },
      ],
    },
  ],
} as const satisfies SettingsPageShape
