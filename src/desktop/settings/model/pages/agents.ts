import type { SettingsPageShape } from "../settings-shape"

export const agentsPage = {
  id: "agents",
  label: "Installed agents",
  scope: "agents",
  kind: "workspace",
  tabs: [
    {
      id: "agents",
      label: "Agents",
      keywords: "cli program path version update install check runtime",
      settings: [],
    },
  ],
} as const satisfies SettingsPageShape
