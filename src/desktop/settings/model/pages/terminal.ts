import type { SettingsPageShape } from "../settings-shape"

export const terminalPage = {
  id: "terminal",
  label: "Terminal",
  scope: "general",
  kind: "device",
  feature: "terminal-settings",
  tabs: [
    {
      id: "terminal-resume",
      label: "Resume",
      keywords: "osc 7577 restart restore reopen programs agent nvim filter",
      settings: [
        {
          id: "terminal-resume",
          label: "Resume programs after a restart",
          keywords: "osc 7577 restore reopen restart",
        },
        {
          id: "terminal-resume-programs",
          label: "Programs",
          keywords: "allow never rules filter name path folder flags arguments",
        },
        {
          id: "terminal-resume-kept",
          label: "Kept programs",
          detail: "Closing a terminal forgets its saved program.",
          keywords: "saved records forget",
        },
      ],
    },
  ],
} as const satisfies SettingsPageShape
