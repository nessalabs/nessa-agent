import { costLimits, css, teams, usageTableFindings, openTeamsTab } from "../shared.mjs"

export const screens = [
  {
    name: "usage-and-limits",
    page: `/${costLimits.page}`,
    ready: css.workspace,
    size: { width: 1180, height: 900 },
    open: async (page) => {
      await openTeamsTab(page, costLimits.tab)
      await page.locator(costLimits.row).first().waitFor()
    },
    check: usageTableFindings,
    sources: [
      "src/desktop/usage/ui/usage-view.tsx",
      "src/desktop/usage/ui/limit-cell.tsx",
      "src/desktop/usage/ui/usage.css",
      "src/desktop/settings/ui/usage-tab.tsx",
      "src/desktop/settings/ui/settings.css",
      "src/desktop/settings/ui/settings-tabs.tsx",
      "src/desktop/settings/ui/teams-context.tsx",
      "src/desktop/ui/choice-menu.tsx",
      "src/desktop/main.tsx",
    ],
  },
  {
    name: "cost-limit-editor",
    page: `/${costLimits.page}`,
    ready: css.workspace,
    size: { width: 1180, height: 900 },
    open: async (page) => {
      await openTeamsTab(page, costLimits.tab)
      await page.locator(`${costLimits.row} ${costLimits.cell}`).first().click()
      await page.locator(costLimits.editor).getByRole("textbox").waitFor()
    },
    sources: ["src/desktop/usage/ui/limit-editor.tsx"],
  },
  {
    name: "organization-cost-limit-editor",
    page: `/${costLimits.page}`,
    ready: css.workspace,
    size: { width: 1180, height: 900 },
    open: async (page) => {
      await openTeamsTab(page, costLimits.tab)
      await page.locator(costLimits.row).first().waitFor()
      await page.locator(costLimits.cap).click()
      await page.locator(costLimits.editor).getByRole("textbox").waitFor()
    },
    sources: ["src/desktop/usage/ui/limit-editor.tsx"],
  },
  {
    name: "team-cost-limit",
    page: `/${costLimits.page}`,
    ready: css.workspace,
    size: { width: 1180, height: 900 },
    open: async (page) => {
      await openTeamsTab(page, costLimits.groups)
      await page
        .locator(".settings-teams .teams-list")
        .getByText("Design", { exact: true })
        .click()
      await page.locator(costLimits.section).waitFor()
    },
    sources: [
      "src/desktop/usage/ui/cost-limit-section.tsx",
      "src/desktop/teams/ui/team-page.tsx",
      "src/desktop/settings/ui/teams-tab.tsx",
    ],
  },
  {
    name: "usage-limits-unread",
    page: `/${costLimits.page}?state=limits-down`,
    ready: css.workspace,
    size: { width: 1180, height: 900 },
    open: async (page) => {
      await openTeamsTab(page, costLimits.tab)
      await page.locator(costLimits.row).first().waitFor()
      await page.locator(costLimits.usage).getByText("Try again").waitFor()
    },
    sources: ["src/desktop/usage/ui/usage-view.tsx"],
  },
  {
    ...teams("team", ["model-keys-section.tsx"], "&team=design"),
    name: "team-model-keys",
    open: async (page) => {
      await page
        .locator("[data-model-keys] [data-model-key]")
        .first()
        .scrollIntoViewIfNeeded()
    },
  },
  {
    ...teams("team", ["model-keys-section.tsx"], "&team=design"),
    name: "team-model-key-sheet",
    open: async (page) => {
      await page.getByRole("button", { name: "Add the Anthropic key" }).click()
      await page.locator("[data-model-key-sheet]").waitFor()
    },
  },
  ...[
    ["team-move-dialog", "Move into another group…", "move-into-dialog.tsx"],
    ["team-delete-dialog", "Delete group…", "delete-team-dialog.tsx"],
  ].map(([name, item, file]) => ({
    ...teams("team", [file, "src/desktop/teams/teams.states.tsx"], "&team=design"),
    name,
    open: async (page) => {
      await page.getByRole("button", { name: "Group actions" }).click()
      await page.getByRole("menuitem", { name: item }).click()
      await page.getByRole("dialog").waitFor()
    },
  })),
  {
    name: "team-cost-limit-unread",
    page: `/${costLimits.page}?state=limits-down`,
    ready: css.workspace,
    size: { width: 1180, height: 900 },
    open: async (page) => {
      await openTeamsTab(page, costLimits.groups)
      await page
        .locator(".settings-teams .teams-list")
        .getByText("Design", { exact: true })
        .click()
      await page.locator(costLimits.section).getByText("Try again").waitFor()
    },
    sources: ["src/desktop/usage/ui/cost-limit-section.tsx"],
  },
]
