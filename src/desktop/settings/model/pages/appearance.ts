import type { SettingsPageShape } from "../settings-shape"

export const appearancePage = {
  id: "appearance",
  label: "Appearance",
  scope: "general",
  kind: "device",
  tabs: [
    {
      id: "theme",
      label: "Theme",
      keywords: "light colour color icons",
      settings: [
        {
          id: "color-scheme",
          label: "Light or dark",
          keywords: "theme mode night day system",
        },
        {
          id: "theme-colour",
          label: "Theme",
          keywords: "theme colour color light graphite ocean ember dusk",
        },
        {
          id: "icon-family",
          label: "Icons",
          keywords: "symbols glyphs lucide",
        },
      ],
    },
    {
      id: "header",
      label: "Header",
      keywords: "picture image scene tint greeting",
      settings: [
        {
          id: "tint-from-picture",
          label: "Tint app from header picture",
          keywords: "colour color image palette",
        },
        {
          id: "picture-in-conversations",
          label: "Show picture in chats",
          keywords: "image scene sliver pane band",
        },
        {
          id: "show-greeting",
          label: "Show greeting",
          keywords: "hello home welcome composer",
        },
      ],
    },
    {
      id: "motion",
      label: "Motion",
      keywords: "animation reduce movement",
      settings: [
        {
          id: "animations",
          label: "Animations",
          keywords: "reduce motion transitions",
        },
        {
          id: "drifting-light",
          label: "Drifting light",
          detail: "Subtle ambient background motion.",
          keywords: "ambient background",
        },
      ],
    },
    {
      id: "new-tab",
      label: "New tab",
      keywords: "recent sites history browser",
      settings: [
        {
          id: "new-tab-recents",
          label: "Show recent sites in new tabs",
          keywords: "history browser visited",
        },
      ],
    },
  ],
} as const satisfies SettingsPageShape
