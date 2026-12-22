import type { SettingsPageShape } from "../settings-shape"

export const workspacePage = {
  id: "workspace",
  label: "Workspace",
  scope: "general",
  kind: "device",
  tabs: [
    {
      id: "layout",
      label: "Layout",
      keywords: "columns sidebar panes split",
      settings: [
        {
          id: "workspace-layout",
          label: "Layout",
          keywords: "columns sidebar issues board",
        },
        {
          id: "show-session-list",
          layouts: ["columns"],
          label: "Show session list",
          keywords: "column sidebar sessions",
        },
        {
          id: "cmd-click-beside",
          label: "⌘-click opens beside",
          detail: "Off replaces the focused pane.",
          keywords: "command split pane",
        },
      ],
    },
    {
      id: "sessions",
      label: "Sessions",
      keywords: "history archive conversations",
      settings: [
        {
          id: "running-first",
          layouts: ["columns"],
          label: "Keep running sessions at the top",
          keywords: "sort order",
        },
      ],
    },
    {
      id: "keyboard",
      label: "Keyboard",
      keywords: "shortcuts keys hotkeys",
      settings: [
        {
          id: "shortcuts",
          label: "Shortcuts",
          keywords: "keys hotkeys",
        },
      ],
    },
    {
      id: "installed-apps",
      label: "Apps",
      keywords: "app apps install static create review open stop uninstall remove",
      settings: [
        {
          id: "installed-apps",
          label: "Installed apps",
          detail: "Open, stop or uninstall your apps.",
          keywords: "app apps installed open stop uninstall remove window",
        },
        {
          id: "create-app",
          label: "Create an app",
          detail: "Create and install a new app.",
          keywords: "app create new starter install",
        },
      ],
    },
  ],
} as const satisfies SettingsPageShape
