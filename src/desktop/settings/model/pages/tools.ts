import { toolLooks } from "../../../tools/model/tools"
import type { SettingsPageShape } from "../settings-shape"

export const toolsPage = {
  id: "tools",
  label: "Tools",
  scope: "general",
  kind: "workspace",
  gate: "tools",
  tabs: [
    {
      id: "tools",
      label: "Tools",
      keywords: "developer tools beside a chat show hide off",
      settings: [
        {
          id: "tool-services",
          label: toolLooks.services.name,
          detail: toolLooks.services.detail,
          keywords: "server ports logs running",
        },
        {
          id: "tool-keys",
          label: toolLooks.keys.name,
          detail: toolLooks.keys.detail,
          keywords: "secrets key token",
        },
        {
          id: "tool-database",
          label: toolLooks.database.name,
          detail: toolLooks.database.detail,
          keywords: "postgres sqlite sql tables",
        },
        {
          id: "tool-api",
          label: toolLooks.api.name,
          detail: toolLooks.api.detail,
          keywords: "requests http rest endpoints",
        },
        {
          id: "suggest-tools",
          label: "Let agents suggest tools",
          detail: "Once per project.",
          keywords: "suggest suggestions offer",
        },
      ],
    },
  ],
} as const satisfies SettingsPageShape
