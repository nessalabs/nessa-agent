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
          label: "Show chat list",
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
      label: "Chats",
      keywords: "sessions history archive conversations",
      settings: [
        {
          id: "running-first",
          layouts: ["columns"],
          label: "Keep running chats at the top",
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
        {
          id: "hold-to-ask",
          label: "Hold to ask",
          detail:
            "Hold, speak and let go. Nessa gets your words and a picture of your screen.",
          keywords: "voice speak screenshot option control floating panel",
          localOnly: true,
        },
      ],
    },
  ],
} as const satisfies SettingsPageShape
