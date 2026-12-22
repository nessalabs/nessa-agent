import type { SettingsPageShape } from "../settings-shape"

export const pluginsPage = {
  id: "plugins",
  label: "Plugins",
  scope: "general",
  kind: "workspace",
  tabs: [
    {
      id: "plugins",
      label: "Plugins",
      keywords:
        "plugin plugins extensions installed apps mcp servers hooks cookie helpers add",
      settings: [],
    },
  ],
} as const satisfies SettingsPageShape
