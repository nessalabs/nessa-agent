import { css, keys, teamsPreview } from "./selectors.mjs"

const teams = (view, query = "") => ({
  name: `teams-${view}`,
  page: `${teamsPreview.page}?view=${view}${query}`,
  ready: teamsPreview.ready,
  size: { width: 760, height: 900 },
  sources: ["src/desktop/teams/", "teams-preview.html"],
})

export const screens = [
  {
    name: "workspace",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1440, height: 900 },
    sources: [
      "src/desktop/main.tsx",
      "src/desktop/styles.css",
      "src/desktop/ui/",
      "src/desktop/workspace/ui/chrome/",
      "src/desktop/workspace/ui/layouts/",
      "src/desktop/workspace/ui/panes/",
      "src/desktop/workspace/ui/session-",
      "src/desktop/workspace/ui/source-list/",
      "src/desktop/workspace/ui/transcript/",
      "src/desktop/workspace/ui/tray/",
      "src/desktop/workspace/ui/workspace-frame.tsx",
      "src/conversation/ui/",
      "src/styles.css",
      "src/main.tsx",
      "desktop.html",
      "nessa-ui-revision",
    ],
  },
  {
    name: "settings",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await page.keyboard.press(keys.settings)
      await page.locator(css.settings).waitFor()
    },
    sources: ["src/desktop/settings/", "src/desktop/devices/", "src/desktop/clouds/"],
  },
  teams("list"),
  teams("team", "&team=design"),
  teams("access"),
  teams("owner"),
]
