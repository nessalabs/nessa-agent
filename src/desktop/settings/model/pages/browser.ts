import type { SettingsPageShape } from "../settings-shape"

export const browserPage = {
  id: "browser",
  label: "Browser",
  scope: "general",
  kind: "device",
  tabs: [
    {
      id: "browser",
      label: "Browser",
      keywords: "search engine sign-in cookies download",
      settings: [
        {
          id: "search-with",
          label: "Search with",
          keywords: "google bing duckduckgo search engine",
        },
        {
          id: "swipe-rest",
          label: "Open a page you rest on",
          detail: "Swipe with two fingers and keep dragging to see the list.",
          keywords: "swipe back forward gesture trackpad history list seconds click",
        },
        {
          id: "browser-sign-out",
          label: "Sign out of all",
          keywords: "sign out sites cookies",
        },
      ],
    },
  ],
} as const satisfies SettingsPageShape
