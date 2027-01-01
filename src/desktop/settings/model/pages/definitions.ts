import type { SettingsPageShape } from "../settings-shape"

export const definitionsPage = {
  id: "definitions",
  label: "Agents and skills",
  scope: "general",
  kind: "workspace",
  tabs: [
    {
      id: "definitions",
      label: "Agents and skills",
      keywords:
        "agent agents skill skills prompt instructions slash command commands subagent import add bring in versions",
      settings: [],
    },
  ],
} as const satisfies SettingsPageShape
