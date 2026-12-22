import type { SettingsPageShape } from "../settings-shape"

export const aboutPage = {
  id: "about",
  label: "About",
  scope: "general",
  kind: "device",
  group: "App",
  tabs: [
    {
      id: "about",
      label: "About",
      keywords: "version acknowledgements licence",
      settings: [
        {
          id: "version",
          label: "Version",
          keywords: "build release",
        },
      ],
    },
  ],
} as const satisfies SettingsPageShape
