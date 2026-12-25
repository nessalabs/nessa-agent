import type { SettingsPageShape } from "../settings-shape"

export const advancedPage = {
  id: "advanced",
  label: "Advanced",
  scope: "general",
  kind: "device",
  group: "App",
  tabs: [
    {
      id: "mode",
      label: "Mode",
      keywords: "simple advanced mode features show hide composer model",
      settings: [
        {
          id: "advanced-mode",
          label: "Advanced mode",
          detail: "Choose which features to show.",
          keywords: "simple features show hide",
        },
      ],
    },
    {
      id: "experimental",
      label: "Experimental",
      keywords: "labs preview previews experiments features try",
      settings: [
        {
          id: "subagents-preview",
          label: "Subagents",
          detail: "Show delegated subagents panel.",
          keywords: "delegation children agents panel",
        },
      ],
    },
    {
      id: "mock-agents",
      label: "Mock agents",
      keywords: "mock mocks fake test scripted launch source program restart",
      gate: "mock-agents",
      settings: [],
    },
    {
      id: "outside-apps",
      label: "Outside apps",
      keywords: "keys key api token dashboard script external programs outside revoke",
      settings: [],
    },
    {
      id: "setup",
      label: "Setup",
      gate: "setup",
      keywords: "onboarding first run welcome intro tour",
      settings: [
        {
          id: "replay-onboarding",
          label: "Replay onboarding",
          detail: "Run first-time setup again.",
          keywords: "onboarding setup welcome first run again restart intro",
        },
      ],
    },
  ],
} as const satisfies SettingsPageShape
