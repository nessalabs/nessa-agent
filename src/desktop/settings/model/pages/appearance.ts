import type { SettingsPageShape } from "../settings-shape"

export const appearancePage = {
  id: "appearance",
  label: "Appearance",
  scope: "general",
  kind: "device",
  tabs: [
    {
      id: "light-or-dark",
      label: "Appearance",
      keywords: "",
      settings: [
        {
          id: "color-scheme",
          label: "Light or dark",
          keywords: "theme colour color mode night day system",
        },
        {
          id: "card-text-size",
          label: "Text on Nessa’s cards",
          detail: "The small cards Nessa shows beside your work.",
          keywords: "font size bigger larger smaller read see accessibility screen",
        },
      ],
    },
    {
      id: "header",
      label: "Header",
      keywords: "picture image tint greeting",
      settings: [
        {
          id: "tint-from-picture",
          label: "Tint app from header picture",
          keywords: "colour color image palette",
        },
        {
          id: "picture-in-conversations",
          label: "Show picture in chats",
          keywords: "image sliver pane band",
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
