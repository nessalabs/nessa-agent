import { css, keys, teamsPreview } from "./selectors.mjs"

const TEAMS = "src/desktop/teams/ui/"

const teams = (view, files, query = "") => ({
  name: `teams-${view}`,
  page: `${teamsPreview.page}?view=${view}${query}`,
  ready: teamsPreview.ready,
  size: { width: 760, height: 900 },
  sources: [
    "teams-preview.html",
    "src/desktop/teams/preview.tsx",
    `${TEAMS}teams.css`,
    `${TEAMS}team-marks.tsx`,
    ...files.map((file) => `${TEAMS}${file}`),
  ],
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
      "src/desktop/ui/ambient-light.tsx",
      "src/desktop/ui/column-header.",
      "src/desktop/ui/composer.tsx",
      "src/desktop/ui/desktop-window.tsx",
      "src/desktop/ui/icon-button.",
      "src/desktop/ui/icons/",
      "src/desktop/ui/identity.",
      "src/desktop/ui/list-row.",
      "src/desktop/ui/pill-ink.css",
      "src/desktop/ui/resize-edge.",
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
    sources: [
      "src/desktop/settings/ui/settings-controls.tsx",
      "src/desktop/settings/ui/settings-layout.tsx",
      "src/desktop/settings/ui/settings-masthead.tsx",
      "src/desktop/settings/ui/settings-surface.tsx",
      "src/desktop/settings/ui/settings-tabs.tsx",
      "src/desktop/settings/ui/settings-view.tsx",
      "src/desktop/settings/ui/settings.css",
    ],
  },
  teams("list", ["teams-list.tsx"]),
  teams("team", ["team-page.tsx", "people-section.tsx"], "&team=design"),
  teams("access", ["project-access.tsx"]),
  teams("owner", ["owner-choices.tsx", "radio-list.tsx"]),
]
