import {
  css,
  librarySources,
  linkedFolderScreens,
  chatPlaceScreens,
  terminalSources,
  openTerminal,
  appPaneSources,
  openAppPane,
  advancedMode,
  projectSettings,
  issuesLayout,
  chooseIssuesLayout,
  openProjectNewTab,
  openProjectBrowser,
  dragBrowserBeside,
} from "../shared.mjs"

const chatCardSources = [
  "src/desktop/chat-card/",
  "src/desktop/workspace/ui/source-list/thread-row.tsx",
]

const restOnChat = async (page, row, shows = "pull") => {
  await page.locator(row).first().scrollIntoViewIfNeeded()
  const box = await page.locator(row).first().boundingBox()
  await page.mouse.move(box.x + 60, box.y + box.height / 2, { steps: 3 })
  await page.locator(`[data-chat-card-row="${shows}"]`).waitFor()
}

const setAsideSources = [
  "src/desktop/reminders/",
  "src/desktop/issues/ui/set-aside.tsx",
  "src/desktop/issues/ui/project-chats.tsx",
  "src/desktop/issues/ui/project-chats.css",
]

const openChatsPage = async (page) => {
  await advancedMode(page)
  await issuesLayout(page)
  await page.locator(".issues-side").getByText("gateway", { exact: true }).first().click()
  await page.getByRole("button", { name: "Add", exact: true }).click()
  await page
    .getByRole("button", { name: /^Chats/ })
    .first()
    .click()
  await page.locator(".project-chats-item").first().waitFor()
}

const remindOf = async (page) => {
  const row = page
    .locator('.project-chats-group:not([data-group="aside"], [data-group="due"])')
    .locator(".project-chats-item", { has: page.locator(".project-chats-remind") })
    .first()
  await row.hover()
  await row.getByRole("button", { name: "Remind me" }).click()
  await page.getByRole("menuitem", { name: "Pick a time…" }).waitFor()
}

const setAside = async (page, choice) => {
  await remindOf(page)
  await page.getByRole("menuitem", { name: choice }).click()
}

export const screens = [
  {
    name: "chat-card-sidebar",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1280, height: 800 },
    open: async (page) => {
      await page.evaluate(() =>
        localStorage.setItem("nessa.desktop.workspace-layout", "sidebar"),
      )
      await advancedMode(page)
      await restOnChat(page, '.workspace-thread-row[data-chat-card="rate-limit"]')
    },
    sources: chatCardSources,
  },
  {
    name: "chat-card-chat-list",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1280, height: 800 },
    open: async (page) => {
      await page.evaluate(() =>
        localStorage.setItem("nessa.desktop.workspace-layout", "columns"),
      )
      await advancedMode(page)
      await restOnChat(page, '.workspace-session[data-chat-card="split-panes"]', "code")
    },
    sources: [
      ...chatCardSources,
      "src/desktop/workspace/ui/session-list/session-list.tsx",
    ],
  },
  {
    name: "set-aside-menu",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1280, height: 800 },
    open: async (page) => {
      await openChatsPage(page)
      await setAside(page, "In an hour")
      await remindOf(page)
    },
    sources: setAsideSources,
  },
  {
    name: "set-aside-due",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1280, height: 800 },
    open: async (page) => {
      await page.clock.install()
      await openChatsPage(page)
      await setAside(page, "In an hour")
      await setAside(page, "Tomorrow")
      await page.clock.fastForward("02:00:00")
      await page.locator('.project-chats-group[data-group="due"]').waitFor()
    },
    sources: setAsideSources,
  },
  {
    name: "set-aside-pick-a-time",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1280, height: 800 },
    open: async (page) => {
      await openChatsPage(page)
      await setAside(page, "Pick a time…")
      await page.getByRole("dialog", { name: "Remind me" }).waitFor()
    },
    sources: setAsideSources,
  },
  {
    name: "set-aside-presets",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1280, height: 800 },
    open: async (page) => {
      await openChatsPage(page)
      await setAside(page, "Edit presets…")
      await page.getByRole("dialog", { name: "Reminder presets" }).waitFor()
    },
    sources: setAsideSources,
  },
  {
    name: "project-app-pane",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1280, height: 800 },
    open: async (page) => {
      await issuesLayout(page)
      await page
        .locator(".issues-side")
        .getByText("desktop-app", { exact: true })
        .first()
        .click()
      await page.locator(".project-page").waitFor()
      await openAppPane(page, "Student workspace")
    },
    sources: [...appPaneSources, "src/desktop/installed-apps/ui/open-app-beside.tsx"],
  },
  {
    name: "project-terminal-tab",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1280, height: 800 },
    open: async (page) => {
      await issuesLayout(page)
      await page
        .locator(".issues-side")
        .getByText("desktop-app", { exact: true })
        .first()
        .click()
      await page.locator(".project-page").waitFor()
      await openTerminal(page, ".project-page")
    },
    sources: [...terminalSources, "src/desktop/issues/ui/project-page.css"],
  },
  {
    name: "project-settings-access",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1280, height: 800 },
    open: async (page) => {
      await advancedMode(page)
      await projectSettings(page, "brand-site")
      await page.locator('[data-channel-settings-tab="access"]').click()
      await page.locator("[data-project-access]").waitFor()
    },
    sources: [
      "src/desktop/workspace/ui/channel-settings/",
      "src/desktop/teams/ui/project-access.tsx",
      "src/desktop/teams/ui/people-section.tsx",
    ],
  },
  {
    name: "project-settings-switch-place",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1280, height: 800 },
    open: async (page) => {
      await projectSettings(page, "desktop-app")
      await page.locator('[data-channel-place="cloud"]').click()
      await page.locator("[data-place-confirm]").waitFor()
    },
    sources: ["src/desktop/workspace/ui/channel-settings/"],
  },
  {
    name: "project-settings-new-branches",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1280, height: 800 },
    open: async (page) => {
      await advancedMode(page)
      await projectSettings(page, "desktop-app")
      await page.locator("[data-thread-branches]").waitFor()
      const control = page.getByRole("switch", { name: "New branch for each task" })
      await control.focus()
      await page.keyboard.press("Space")
      await page
        .locator('[data-thread-branches] [role="switch"][aria-checked="false"]')
        .waitFor()
    },
    sources: [
      "src/desktop/workspace/ui/channel-settings/thread-branches.tsx",
      "src/desktop/settings/ui/settings.css",
    ],
  },
  {
    name: "project-settings-worktrees",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1280, height: 800 },
    open: async (page) => {
      await advancedMode(page)
      await projectSettings(page, "desktop-app")
      await page.locator('[data-channel-settings-tab="worktrees"]').click()
      await page.locator("[data-worktree-removed]").waitFor()
      await page.waitForTimeout(300)
    },
    sources: [
      "src/desktop/workspace/ui/channel-settings/",
      "src/desktop/settings/ui/worktree-list-rows.tsx",
      "src/desktop/settings/adapters/sample-worktrees.ts",
    ],
  },
  {
    name: "project-settings-who-does-what",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1280, height: 800 },
    open: async (page) => {
      await advancedMode(page)
      await projectSettings(page, "desktop-app")
      await page.locator('[data-channel-settings-tab="steps"]').click()
      await page.locator("[data-step-agent]").first().waitFor()
    },
    sources: [
      "src/desktop/workspace/ui/channel-settings/",
      "src/desktop/ui/catalogue-model-picker.tsx",
    ],
  },
  {
    name: "project-settings-tools",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1280, height: 800 },
    open: async (page) => {
      await advancedMode(page)
      await projectSettings(page, "desktop-app")
      await page.locator('[data-channel-settings-tab="tools"]').click()
      await page.locator("[data-project-tools] [data-tool]").first().waitFor()
    },
    sources: [
      "src/desktop/workspace/ui/channel-settings/channel-settings-sheet.tsx",
      "src/desktop/tools/ui/project-tools-page.tsx",
    ],
  },
  ...chatPlaceScreens,
  ...linkedFolderScreens,
  {
    name: "workspace-switcher",
    page: "/desktop.html?workspace-preview=switcher",
    ready: "[data-workspace-switcher]",
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await page.locator("[data-workspace-switcher]").click()
      await page.locator("[data-workspace-switcher-menu]").waitFor()
    },
    sources: [
      "src/desktop/workspace/ui/active-workspace-context.tsx",
      "src/desktop/workspace/ui/workspace-switcher.",
    ],
  },
  {
    name: "workspace-owner-note",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await page.getByText("Frosted sidebar loses blur mid-slide").first().click()
      await page.locator("[data-note]").first().waitFor()
      await page.mouse.move(1400, 880)
    },
    sources: [
      "src/conversation/ui/transcript-note.tsx",
      "src/desktop/workspace/ui/transcript/message.tsx",
    ],
  },
  {
    name: "project-new-tab",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1440, height: 900 },
    open: openProjectNewTab,
    sources: [
      "src/desktop/issues/ui/new-tab.",
      "src/desktop/issues/ui/project-page.",
      "src/desktop/issues/ui/tab-keys.ts",
    ],
  },
  {
    name: "project-app-page",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await openProjectNewTab(page)
      await page
        .locator(".project-new-tab-tile", { hasText: "Student workspace" })
        .click()
      await page
        .locator("[data-app-view]:not([hidden]) [data-mounted-app-frame]")
        .waitFor()
      await page.waitForTimeout(400)
    },
    sources: [
      "src/desktop/issues/ui/app-homes.",
      "src/desktop/issues/ui/new-tab.",
      "src/desktop/issues/ui/project-page.",
    ],
  },
  {
    name: "project-new-chat-header",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await openProjectNewTab(page)
      await page.getByRole("button", { name: "New chat", exact: true }).last().click()
      await page.locator(css.homeCustomize).hover()
      await page.waitForTimeout(400)
    },
    sources: [
      "src/desktop/styles.css",
      "src/desktop/ui/header-",
      "src/desktop/split-panes/adapters/dom/flip.tsx",
      "src/desktop/split-panes/ui/split-panes.css",
    ],
  },
  {
    name: "project-new-tab-suggestions",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await openProjectNewTab(page)
      await page.locator(".project-new-tab-field input").fill("example.com")
      await page.locator(".project-new-tab-row").first().waitFor()
    },
    sources: ["src/desktop/issues/ui/new-tab."],
  },
  {
    name: "project-artifacts",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await openProjectNewTab(page)
      await page.locator(".project-new-tab-tile", { hasText: "Artifacts" }).click()
      await page.locator("[data-project-artifacts] [data-library-card]").first().waitFor()
    },
    sources: librarySources,
  },
  {
    name: "project-tab-card",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await openProjectBrowser(page)
      await page.locator('.project-tabs [role="tab"]').first().click()
      await page.locator('.project-tabs [role="tab"][data-tab^="web:"]').hover()
      await page.locator(".project-tab-card").waitFor()
    },
    sources: ["src/desktop/issues/ui/browser-tab-card.tsx"],
  },
  {
    name: "project-tab-panes-menu",
    scope: ".project-tab-panes",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await openProjectBrowser(page)
      await dragBrowserBeside(page)
      await page.locator(".issues-add:visible").first().click()
      await page.locator("button.project-tab-icon").first().click()
      await page.locator(".project-tab-panes").waitFor()
    },
    sources: ["src/desktop/issues/ui/tab-panes-menu.tsx"],
  },
  {
    name: "projects-page",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await chooseIssuesLayout(page)
      await page.locator(".issues-side .issues-side-row[aria-label='Projects']").click()
      await page.locator(".projects-card").first().waitFor()
    },
    sources: [
      "src/desktop/issues/ui/projects-page.",
      "src/desktop/issues/ui/pinned-projects.",
      "src/desktop/ui/folder/",
      "src/desktop/issues/ui/issues-sidebar.",
      "src/desktop/issues/ui/general-tabs.tsx",
      "src/desktop/issues/ui/issues-layout.tsx",
      "src/desktop/ui/app-face/",
    ],
  },
  {
    name: "project-parked",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await openProjectBrowser(page)
      await page.locator(".project-browser").click({ position: { x: 4, y: 4 } })
      await page.keyboard.press("Alt+ControlOrMeta+p")
      await page.locator(".project-park-pill").click()
      await page.locator(".project-park-row").first().waitFor()
    },
    sources: [
      "src/desktop/issues/ui/parked-dock.tsx",
      "src/desktop/issues/model/parked-tabs.ts",
      "src/desktop/browser/address-bar.",
    ],
  },
  {
    name: "quick-switcher",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await page.evaluate(() => document.activeElement?.blur())
      await page.keyboard.press("ControlOrMeta+k")
      await page.locator(".workspace-switcher").waitFor()
    },
    sources: [
      "src/desktop/workspace/ui/quick-switcher/",
      "src/desktop/workspace/ui/terminals/terminal-icon.",
      "src/desktop/workspace/ui/chrome/agent-tile.tsx",
    ],
  },
  {
    name: "new-project",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1440, height: 900 },
    open: async (page) => {
      const head = page.locator(`${css.sidebar} .workspace-section-head`).first()
      await head.hover()
      await head.locator(".workspace-section-add").click()
      await page.locator(css.newProject).waitFor()
    },
    sources: ["src/desktop/workspace/ui/channel-creation/"],
  },
  {
    name: "agents-peek",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await page.locator(`${css.sidebar} .agents-overview-entry`).first().click()
      await page.locator("[data-overview-item]").first().click()
      await page.locator(css.peekConversation).waitFor()
    },
    sources: [
      "src/desktop/workspace/ui/overview/",
      "src/desktop/workspace/ui/transcript/approval-request.tsx",
      "src/desktop/workspace/ui/transcript/approval-card.css",
    ],
  },
]
