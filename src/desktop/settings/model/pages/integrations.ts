import type { SettingsPageShape } from "../settings-shape"

export const integrationsPage = {
  id: "integrations",
  label: "MCP servers",
  scope: "agents",
  kind: "workspace",
  group: "Tools",
  tabs: [
    {
      id: "integrations",
      label: "MCP servers",
      keywords: "mcp servers tools integrations",
      settings: [
        {
          id: "mcp-servers",
          label: "MCP servers",
          keywords: "tools model context protocol",
        },
      ],
    },
  ],
} as const satisfies SettingsPageShape
