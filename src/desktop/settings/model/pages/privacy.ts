import type { SettingsPageShape } from "../settings-shape"

export const privacyPage = {
  id: "privacy",
  label: "Privacy and permissions",
  scope: "general",
  kind: "device",
  group: "Account",
  tabs: [
    {
      id: "access",
      label: "Access",
      keywords: "permissions approval ask shield",
      settings: [
        {
          id: "remembered-rules",
          label: "Remembered rules",
          detail: "Tools you always allow or deny per project.",
          keywords: "allow deny permission rule revoke project",
        },
        {
          id: "trusted-apps",
          label: "Apps you always allow",
          detail: "Apps allowed to send messages without asking.",
          keywords: "app mcp always allow trust revoke message",
        },
        {
          id: "review-notices",
          label: "Review notifications",
          detail: "Notify when a review is waiting.",
          keywords: "notify notification desktop phone permission review waiting",
        },
      ],
    },
    {
      id: "native-hooks",
      label: "Native hooks",
      keywords: "hooks approve deny change tool call startup trust",
      settings: [],
    },
  ],
} as const satisfies SettingsPageShape
