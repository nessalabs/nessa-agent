import type { SettingsPageShape } from "./shape"

export const enterprisePage = {
  id: "enterprise",
  label: "Enterprise",
  scope: "teams",
  kind: "workspace",
  group: "Organization",
  tabs: [
    {
      id: "enterprise",
      label: "Enterprise",
      keywords: "enterprise organizations organization company companies",
      settings: [
        {
          id: "enterprise",
          label: "Enterprise",
          keywords: "enterprise organizations company",
        },
      ],
    },
  ],
} as const satisfies SettingsPageShape
