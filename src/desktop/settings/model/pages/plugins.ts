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
        "plugin plugins extensions installed app apps open stop pin uninstall remove mcp servers hooks cookie helpers add",
      settings: [],
    },
  ],
} as const satisfies SettingsPageShape
