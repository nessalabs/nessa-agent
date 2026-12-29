import { css, secretScreens, openStudentApp } from "../shared.mjs"

export const screens = [
  ...secretScreens,
  {
    name: "settings-decisions",
    page: "/settings-preview.html?view=decisions",
    ready: "[data-auto-pick-amount]:enabled",
    size: { width: 1440, height: 900 },
    open: async (page) => {
      const wait = page.locator("[data-auto-pick-amount]")
      await wait.fill("0")
      await wait.press("Enter")
      await page.locator(".settings-decisions-problem").waitFor()
    },
    sources: [
      "settings-preview.html",
      "src/desktop/settings/fixture/preview.tsx",
      "src/desktop/settings/ui/decision-settings-rows.tsx",
      "src/desktop/settings/model/decision-wait",
      "src/desktop/ui/choice-menu.",
    ],
  },
  {
    name: "settings-terminal-overflow",
    page: "/settings-preview.html?view=terminal-overflow",
    ready: ".settings",
    size: { width: 1280, height: 900 },
    open: async (page) => {
      await page.locator("[data-terminal-resume-kept]").first().scrollIntoViewIfNeeded()
    },
    sources: ["src/desktop/settings/ui/terminal-resume-rows.tsx"],
  },
  {
    name: "settings-environments",
    page: "/settings-preview.html?view=environments",
    ready: "[data-settings-environment]",
    size: { width: 1280, height: 900 },
    sources: [
      "src/desktop/settings/fixture/environments-fixture.ts",
      "src/desktop/settings/fixture/preview.tsx",
      "src/desktop/settings/ui/chat-tab.tsx",
      "src/desktop/settings/ui/decision-settings-rows.tsx",
      "src/desktop/settings/ui/environment-context.tsx",
      "src/desktop/settings/ui/environment-notes.tsx",
      "src/desktop/settings/ui/environment-picker.tsx",
      "src/desktop/settings/ui/nessa-reply-style.tsx",
      "src/desktop/settings/ui/reply-style-control.tsx",
      "src/desktop/settings/ui/settings-controls.tsx",
      "src/desktop/settings/ui/settings-layout.tsx",
      "src/desktop/settings/ui/settings-masthead.tsx",
      "src/desktop/settings/ui/settings.css",
      "src/desktop/ui/choice-menu.tsx",
    ],
  },
  {
    name: "settings-environments-missed",
    page: "/settings-preview.html?view=environments",
    ready: "[data-settings-environment]",
    size: { width: 700, height: 800 },
    open: async (page) => {
      await page.locator('[data-setting="auto-pick"] [data-choice-trigger]').click()
      await page
        .getByRole("menuitemradio", { name: "Pick after a wait", exact: true })
        .click()
      await page.getByText("Acme missed this change.").first().waitFor()
    },
    sources: [
      "src/desktop/settings/ui/decision-settings-rows.tsx",
      "src/desktop/settings/ui/environment-notes.tsx",
      "src/desktop/settings/ui/settings-layout.tsx",
    ],
  },
  {
    name: "settings-environments-sidebar-hidden",
    page: "/settings-preview.html?view=environments",
    ready: "[data-settings-environment]",
    size: { width: 1280, height: 900 },
    open: async (page) => {
      await page.getByRole("button", { name: /^Hide Sidebar/ }).click()
      await page.getByRole("button", { name: "Close settings" }).waitFor()
    },
    sources: [
      "src/desktop/settings/ui/settings-layout.tsx",
      "src/desktop/settings/ui/settings.css",
    ],
  },
  {
    name: "settings-environments-one",
    page: "/settings-preview.html?view=environments-accounts",
    ready: "[data-settings-environment]",
    size: { width: 1280, height: 900 },
    sources: [
      "src/desktop/settings/ui/environment-context.tsx",
      "src/desktop/settings/ui/environment-picker.tsx",
    ],
  },
  {
    name: "settings-accounts-usage",
    page: "/settings-preview.html?view=accounts&directory=listed&cloud=limits-usage",
    ready: '[data-cloud-usage="read"]',
    size: { width: 1280, height: 900 },
    sources: [
      "settings-preview.html",
      "src/desktop/settings/fixture/preview.tsx",
      "src/desktop/settings/ui/accounts-tab.tsx",
      "src/desktop/settings/ui/cloud-usage.",
      "src/desktop/settings/ui/nessa-cloud-row.",
    ],
  },
  ...[
    { name: "settings-who-can-unlock", cloud: "servers-allowed" },
    {
      name: "settings-account-outage",
      cloud: "limits-usage&cloudWeather=outage",
      ready: ".cloud-error-code",
    },
    {
      name: "settings-account-not-yours",
      cloud: "account-not-yours",
      open: async (page) => {
        await page.locator("[data-can-unlock] [data-choice-trigger]").click()
        await page.getByRole("menuitemradio", { name: "Only me" }).click()
        await page
          .getByText("Only the person who signed in here can change this.")
          .waitFor()
        await page.getByRole("menu").waitFor({ state: "hidden" })
      },
    },
    {
      name: "account-key-let-servers",
      cloud: "limits-usage",
      open: async (page) => {
        await page.locator("[data-can-unlock] [data-choice-trigger]").click()
        await page.getByRole("menuitemradio", { name: "Me and Nessa" }).click()
        await page.locator("[data-let-servers-unlock]").waitFor()
      },
    },
    { name: "settings-things-locked", cloud: "library-new-computer" },
    {
      name: "account-key-ask",
      cloud: "library-new-computer",
      open: async (page) => {
        await page.getByRole("button", { name: "Open them…" }).click()
        await page.locator('[data-account-key-opening="ask"]').waitFor()
      },
    },
    {
      name: "account-key-code",
      cloud: "library-new-computer",
      open: async (page) => {
        await page.getByRole("button", { name: "Open them…" }).click()
        await page.getByRole("button", { name: "Use recovery code" }).click()
        await page.getByLabel("Recovery code").fill("7KQM-0000")
        await page.getByRole("button", { name: "Open", exact: true }).click()
        await page.getByRole("alert").waitFor()
      },
    },
    {
      name: "account-key-compare",
      cloud: "library-new-computer",
      open: async (page) => {
        await page.getByRole("button", { name: "Open them…" }).click()
        await page.getByRole("button", { name: "Ask my devices" }).click()
        await page.locator('[data-account-key-opening="compare"]').waitFor()
      },
    },
    {
      name: "account-key-start-over",
      cloud: "library-new-computer",
      open: async (page) => {
        await page.getByRole("button", { name: "Open them…" }).click()
        await page.getByRole("button", { name: "Use recovery code" }).click()
        await page.getByRole("button", { name: "I lost it" }).click()
        await page
          .locator('[data-account-key-opening="lost"] button:enabled', {
            hasText: "Delete and start over",
          })
          .waitFor()
      },
    },
    {
      name: "account-key-only-you",
      cloud: "library-offer",
      ready: '[data-setting="cloud-sync"] [role="switch"]',
      open: async (page) => {
        await page.getByRole("switch", { name: "Sync my artifacts" }).click()
        await page.locator("[data-account-key-only-you]").waitFor()
      },
    },
    {
      name: "account-key-who-can-open",
      cloud: "library-offer-help",
      ready: '[data-setting="cloud-sync"] [role="switch"]',
      open: async (page) => {
        await page.getByRole("switch", { name: "Sync my artifacts" }).click()
        await page.getByRole("radio", { name: "Me and Nessa" }).waitFor()
      },
    },
    {
      name: "account-key-open-with-nessa",
      cloud: "library-new-computer-help",
      open: async (page) => {
        await page.getByRole("button", { name: "Open them…" }).click()
        await page.getByRole("button", { name: "Open with Nessa" }).waitFor()
      },
    },
    {
      name: "account-key-let-in-by-nessa",
      cloud: "library-new-computer-help",
      open: async (page) => {
        await page.getByRole("button", { name: "Open them…" }).click()
        await page.getByRole("button", { name: "Open with Nessa" }).click()
        await page.getByRole("button", { name: "See all…" }).click()
        await page.getByText("Let in by Nessa on").waitFor()
      },
    },
    {
      name: "account-key-let-nessa-help",
      cloud: "library-new-computer-help",
      open: async (page) => {
        await page.getByRole("button", { name: "Open them…" }).click()
        await page.getByRole("button", { name: "Open with Nessa" }).click()
        const picks = async (name) => {
          await page.locator("[data-can-unlock] [data-choice-trigger]").click()
          await page.getByRole("menuitemradio", { name }).click()
        }
        await picks("Only me")
        await page.locator('[data-can-unlock="only_me"] button:enabled').waitFor()
        await picks("Me and Nessa")
        await page.getByText("Let Nessa open your things?").waitFor()
      },
    },
    {
      name: "account-key-make-code",
      cloud: "library-offer&vault=no-code",
      ready: '[data-setting="cloud-sync"] [role="switch"]',
      open: async (page) => {
        await page.getByRole("switch", { name: "Sync my artifacts" }).click()
        await page.getByRole("button", { name: "I understand" }).click()
        await page.locator('[data-vault-code="shown"]').waitFor()
      },
    },
    {
      name: "account-key-not-made",
      cloud: "library-offer&vault=elsewhere",
      ready: '[data-setting="cloud-sync"] [role="switch"]',
      open: async (page) => {
        await page.getByRole("switch", { name: "Sync my artifacts" }).click()
        await page.getByRole("button", { name: "I understand" }).click()
        await page.locator("[data-account-key-step]").waitFor()
      },
    },
    {
      name: "account-key-replaced",
      cloud: "key-replaced",
      ready: '[data-account-key-replaced="ask"]',
    },
    {
      name: "account-key-take-back",
      cloud: "key-replaced",
      ready: '[data-account-key-replaced="ask"]',
      open: async (page) => {
        await page.getByRole("button", { name: "No, take it back" }).click()
        await page.getByLabel("Recovery code").fill("7KQM-0000")
        await page.getByRole("button", { name: "Take it back", exact: true }).click()
        await page.getByRole("alert").waitFor()
      },
    },
    {
      name: "settings-key-replaced",
      cloud: "key-replaced",
      ready: '[data-account-key-replaced="ask"]',
      open: async (page) => {
        await page.keyboard.press("Escape")
        await page.locator("[data-account-key-replaced]").waitFor({ state: "detached" })
      },
    },
    { name: "settings-new-code-waits", cloud: "key-new-code" },
    {
      name: "security-new-code-waits",
      cloud: "key-new-code",
      open: async (page) => {
        await page.getByRole("button", { name: "Security", exact: true }).click()
        await page.locator('[data-setting="new-recovery-code"]').waitFor()
      },
    },
    {
      name: "account-key-new-code",
      cloud: "key-new-code",
      open: async (page) => {
        await page.getByRole("button", { name: "Switch…" }).click()
        await page.locator('[data-new-recovery-code="old_code"]').waitFor()
      },
    },
    {
      name: "account-key-lost-code",
      cloud: "key-new-code",
      open: async (page) => {
        await page.getByRole("button", { name: "Switch…" }).click()
        await page.getByRole("button", { name: "I lost it" }).click()
        await page.locator('[data-new-recovery-code="lost"]').waitFor()
      },
    },
    {
      name: "account-key-computers",
      cloud: "limits-usage",
      open: async (page) => {
        await page.getByRole("button", { name: "See all…" }).click()
        await page.locator('[data-account-key-computers="list"]').waitFor()
      },
    },
    {
      name: "account-key-remove-computer",
      cloud: "limits-usage",
      open: async (page) => {
        await page.getByRole("button", { name: "See all…" }).click()
        await page.getByRole("button", { name: "Remove Mac mini" }).click()
        await page.getByLabel("Recovery code").fill("7KQM-0000")
        await page.getByRole("button", { name: "Remove", exact: true }).click()
        await page.getByRole("alert").waitFor()
      },
    },
    {
      name: "account-key-remove-phone",
      cloud: "limits-usage",
      open: async (page) => {
        await page.getByRole("button", { name: "See all…" }).click()
        await page.getByRole("button", { name: "Remove iPhone" }).click()
        await page
          .locator('[data-account-key-computers="remove"] button:enabled', {
            hasText: "Remove",
          })
          .waitFor()
      },
    },
    {
      name: "account-key-sign-out-too",
      cloud: "limits-usage",
      open: async (page) => {
        await page.getByRole("button", { name: "See all…" }).click()
        await page.getByRole("button", { name: "Remove Mac mini" }).click()
        await page.getByLabel("Recovery code").fill("7KQM-4TXD-91RA-VH3E")
        await page.getByRole("button", { name: "Remove", exact: true }).click()
        await page.locator('button:enabled:has-text("Sign out")').waitFor()
      },
    },
    {
      name: "account-key-approve",
      cloud: "library-approve",
      ready: "[data-account-key-approve]",
    },
    {
      name: "account-key-approve-locked",
      cloud: "library-approve&vault=locked",
      ready: "[data-account-key-approve]",
      open: async (page) => {
        await page.getByRole("button", { name: "Approve", exact: true }).click()
        await page.getByLabel("Password", { exact: true }).waitFor()
      },
    },
    {
      name: "settings-computer-asks",
      cloud: "library-approve",
      ready: "[data-account-key-approve]",
      open: async (page) => {
        await page.keyboard.press("Escape")
        await page.locator("[data-account-key-approve]").waitFor({ state: "detached" })
      },
    },
  ].map(({ name, cloud, ready, open }) => ({
    name,
    page: `/settings-preview.html?view=accounts&directory=listed&cloud=${cloud}`,
    ready: ready ?? '[data-setting="who-can-unlock"]',
    size: { width: 1280, height: 900 },
    ...(open ? { open } : {}),
    sources: ["src/desktop/account-key/", "src/desktop/cloud/ui/"],
  })),
  {
    name: "settings-mcp-loading",
    page: "/settings-preview.html",
    ready:
      '[data-mcp-servers="loading"][data-connection="connected"] [data-mcp-skeleton] .desktop-skeleton-bar',
    size: { width: 1440, height: 900 },
    sources: [
      "settings-preview.html",
      "src/desktop/settings/fixture/preview.tsx",
      "src/desktop/settings/ui/integrations-tab.tsx",
      "src/desktop/settings/ui/settings.css",
      "src/desktop/ui/skeleton.",
    ],
  },
  {
    name: "settings-plugins",
    page: "/settings-preview.html?view=plugins",
    ready: '[data-plugin="mcpServer:name:github"]',
    size: { width: 1440, height: 900 },
    sources: [
      "settings-preview.html",
      "src/desktop/settings/fixture/preview.tsx",
      "src/desktop/settings/model/plugins.ts",
      "src/desktop/settings/ui/plugins-tab.tsx",
      "src/desktop/settings/ui/plugins-tab.css",
      "src/desktop/settings/ui/use-mcp-servers.ts",
      "src/desktop/settings/model/mcp-servers.ts",
      "src/desktop/ui/mark-tile.",
    ],
  },
  {
    name: "settings-plugins-workspace",
    page: "/settings-preview.html?view=plugins&workspaces=two",
    ready: '[data-plugin="mcpServer:name:github"]',
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await page.locator("[data-plugins-add]").click()
      await page.locator("[data-plugins-add-folder]").waitFor()
    },
    sources: [
      "src/desktop/installed-apps/ui/use-app-folder.ts",
      "src/desktop/settings/model/plugins.ts",
      "src/desktop/settings/ui/plugins-tab.tsx",
      "src/desktop/settings/ui/plugins-tab.css",
    ],
  },
  {
    name: "settings-plugins-page",
    page: "/settings-preview.html?view=plugins",
    ready: '[data-plugin="mcpServer:name:github"]',
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await page
        .locator('[data-plugin="mcpServer:name:github"] [data-slot="plugin-tile"]')
        .click()
      await page.locator("[data-plugin-page]").waitFor()
    },
    sources: [
      "src/desktop/settings/ui/plugins-tab.tsx",
      "src/desktop/settings/ui/plugins-tab.css",
      "src/desktop/settings/ui/settings-layout.tsx",
      "src/desktop/ui/mark-tile.",
    ],
  },
  {
    name: "settings-plugins-permissions",
    page: "/settings-preview.html?view=plugins&apps=lab",
    ready: '[data-plugin="app:lab-notes"]',
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await page
        .locator('[data-plugin="app:lab-notes"] [data-slot="plugin-tile"]')
        .click()
      await page.locator('[data-app-permission="sessions.change.everywhere"]').waitFor()
    },
    sources: [
      "src/desktop/installed-apps/model/app-permissions.ts",
      "src/desktop/installed-apps/ui/app-permissions.",
      "src/desktop/installed-apps/ui/ask-cards.",
      "src/desktop/installed-apps/ui/use-app-permissions.ts",
      "src/desktop/settings/ui/plugins-tab.",
    ],
  },
  {
    name: "settings-plugins-commands",
    page: "/settings-preview.html?view=plugins&apps=lab",
    ready: '[data-plugin="app:lab-notes"]',
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await page
        .locator('[data-plugin="app:lab-notes"] [data-slot="plugin-tile"]')
        .click()
      await page.locator('[data-command-button="note"] [role=switch]').click()
      const ask = async (command, chord) => {
        await page
          .locator(`[data-command-shortcut="${command}"] [data-command-shortcut-action]`)
          .click()
        await page.keyboard.press(chord)
      }
      await ask("note", "ControlOrMeta+Shift+KeyY")
      await ask("compare", "ControlOrMeta+Shift+KeyA")
      await page.locator('[data-command-shortcut="compare"] [role=alert]').waitFor()
    },
    sources: [
      "src/desktop/installed-apps/adapters/command-choices.ts",
      "src/desktop/installed-apps/model/command-choices.ts",
      "src/desktop/installed-apps/ui/app-commands.",
      "src/desktop/installed-apps/ui/use-chat-commands.ts",
      "src/desktop/settings/ui/plugins-tab.tsx",
    ],
  },
  {
    name: "settings-plugins-catalogue",
    page: "/settings-preview.html?view=plugins&apps=none",
    ready: '[data-plugins-section="team"] [data-plugin]',
    size: { width: 1440, height: 900 },
    sources: [
      "src/desktop/installed-apps/model/app-catalogue.ts",
      "src/desktop/installed-apps/ui/use-app-catalogue.ts",
      "src/desktop/installed-apps/adapters/sample-installed-apps.ts",
      "src/desktop/settings/fixture/preview.tsx",
      "src/desktop/settings/model/plugins.ts",
      "src/desktop/settings/ui/plugins-tab.tsx",
      "src/desktop/settings/ui/plugins-tab.css",
      "src/desktop/ui/mark-tile.",
    ],
  },
  {
    name: "settings-plugins-catalogue-page",
    page: "/settings-preview.html?view=plugins&apps=none",
    ready: '[data-plugins-section="nessa"] [data-plugin]',
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await page
        .locator('[data-plugins-section="nessa"] [data-slot="plugin-tile"]')
        .first()
        .click()
      await page.locator("[data-plugin-page] [data-plugin-add]").waitFor()
    },
    sources: [
      "src/desktop/settings/model/plugins.ts",
      "src/desktop/settings/ui/plugins-tab.tsx",
      "src/desktop/settings/ui/plugins-tab.css",
      "src/desktop/ui/mark-tile.",
    ],
  },
  {
    name: "settings-plugins-update-page",
    page: "/settings-preview.html?view=plugins&apps=old",
    ready: '[data-plugin="app:student-workspace"]',
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await page
        .locator('[data-plugin="app:student-workspace"] [data-slot="plugin-tile"]')
        .click()
      await page.locator("[data-plugin-page] [data-plugin-update]").waitFor()
    },
    sources: [
      "src/desktop/settings/model/plugins.ts",
      "src/desktop/settings/ui/plugins-tab.tsx",
      "src/desktop/settings/ui/plugins-tab.css",
      "src/desktop/ui/mark-tile.",
    ],
  },
  {
    name: "settings-plugins-setup-sheet",
    page: "/settings-preview.html?view=plugins&apps=none",
    ready: '[data-plugins-section="nessa"] [data-plugin]',
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await page
        .locator('[data-plugins-section="nessa"] [data-slot="plugin-tile"]')
        .first()
        .click()
      await page.locator("[data-plugin-page] [data-plugin-add]").click()
      await page.locator("[data-settings-layers] [data-setup-sheet]").waitFor()
    },
    sources: [
      "src/desktop/installed-apps/ui/installed-apps-context.tsx",
      "src/desktop/installed-apps/ui/ask-cards.",
      "src/desktop/installed-apps/ui/setup-sheet.tsx",
      "src/desktop/installed-apps/ui/setup-sheet.css",
      "src/desktop/settings/ui/settings-layout.tsx",
      "src/desktop/settings/ui/settings.css",
    ],
  },
  {
    name: "settings-plugins-critical-sheet",
    page: "/settings-preview.html?view=plugins&apps=none",
    ready: '[data-plugins-section="team"] [data-plugin]',
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await page
        .locator('[data-plugins-section="team"] [data-slot="plugin-tile"]')
        .first()
        .click()
      await page.locator("[data-plugin-page] [data-plugin-add]").click()
      await page.locator('[data-setup-critical="sessions.change.everywhere"]').waitFor()
    },
    sources: [
      "src/desktop/installed-apps/model/setup-sheet.ts",
      "src/desktop/installed-apps/ui/ask-cards.",
      "src/desktop/installed-apps/ui/setup-sheet.tsx",
      "src/desktop/settings/ui/settings.css",
    ],
  },
  {
    name: "settings-linked-devices",
    page: "/settings-preview.html?view=linked-devices",
    ready: '[data-linked="on"] [data-tunnel-more]',
    size: { width: 1440, height: 900 },
    sources: ["src/desktop/settings/ui/tunnel-group.tsx"],
  },
  {
    name: "settings-linked-devices-introduced",
    page: "/settings-preview.html?view=linked-devices&introduced",
    ready: '[data-linked-action="review"]',
    size: { width: 1440, height: 900 },
    sources: ["src/desktop/settings/ui/linked-devices-tab.tsx"],
  },
  {
    name: "settings-linked-devices-tunnel",
    page: "/settings-preview.html?view=linked-devices",
    ready: '[data-linked="on"] [data-tunnel-more]',
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await page.locator(css.tunnelMore).click()
      await page.locator(css.tunnel).waitFor()
    },
    sources: ["src/desktop/settings/ui/tunnel-group.tsx"],
  },
  {
    name: "settings-agents",
    page: "/settings-preview.html?view=agents&claude=outdated",
    ready: '[data-agent-runtime="claude"]',
    size: { width: 1440, height: 900 },
    sources: [
      "src/desktop/settings/ui/agent-runtimes-tab.tsx",
      "src/desktop/settings/ui/agent-runtimes.css",
      "src/desktop/settings/fixture/agent-runtimes-fixture.tsx",
    ],
  },
  {
    name: "settings-agents-loading",
    page: "/settings-preview.html?view=agents&listed=no",
    ready: "[data-agent-runtimes-skeleton]",
    size: { width: 1440, height: 900 },
    sources: ["src/desktop/settings/ui/agent-runtimes-tab.tsx"],
  },
  {
    name: "settings-agents-dialog",
    page: "/settings-preview.html?view=agents&claude=outdated",
    ready: '[data-agent-runtime="claude"]',
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await page.locator('[data-agent-runtime="claude"]').click()
      await page.locator(".agent-runtime-dialog").waitFor()
    },
    sources: [
      "src/desktop/settings/ui/agent-runtimes-tab.tsx",
      "src/desktop/settings/ui/agent-runtimes.css",
    ],
  },
  {
    name: "settings-agents-updating",
    page: "/settings-preview.html?view=agents&claude=updating",
    ready: '[data-agent-runtime="claude"][data-updating]',
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await page.locator('[data-agent-runtime="claude"]').click()
      await page.locator(".agent-runtime-dialog").waitFor()
    },
    sources: ["src/desktop/settings/ui/agent-runtimes-tab.tsx"],
  },
  {
    name: "settings-agents-update-failed",
    page: "/settings-preview.html?view=agents&claude=update-failed",
    ready: '[data-agent-runtime="claude"]',
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await page.locator('[data-agent-runtime="claude"]').click()
      await page.locator(".agent-runtime-dialog").waitFor()
    },
    sources: ["src/desktop/settings/ui/agent-runtimes-tab.tsx"],
  },
  {
    name: "settings-agents-too-new",
    page: "/settings-preview.html?view=agents&claude=too-new",
    ready: '[data-agent-runtime="claude"]',
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await page.locator('[data-agent-runtime="claude"]').click()
      await page.locator(".agent-runtime-dialog").waitFor()
    },
    sources: ["src/desktop/settings/ui/agent-runtimes-tab.tsx"],
  },
  {
    name: "settings-agents-catalog",
    page: "/settings-preview.html?view=agents&catalog=off",
    ready: '[data-agent-runtime="quokka"]',
    size: { width: 1440, height: 900 },
    sources: [
      "src/desktop/settings/ui/agent-runtimes-tab.tsx",
      "src/desktop/settings/ui/agent-runtimes-provider.tsx",
      "src/desktop/settings/fixture/agent-runtimes-fixture.tsx",
    ],
  },
  {
    name: "settings-agents-catalog-enabled",
    page: "/settings-preview.html?view=agents&catalog=enabled",
    ready: '[data-agent-runtime="quokka"]',
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await page.locator('[data-agent-runtime="quokka"]').click()
      await page.locator(".agent-runtime-dialog").waitFor()
    },
    sources: ["src/desktop/settings/ui/agent-runtimes-tab.tsx"],
  },
  {
    name: "settings-agents-turning-off",
    page: "/settings-preview.html?view=agents&catalog=turning-off",
    ready: '[data-agent-runtime="quokka"]',
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await page.locator('[data-agent-runtime="quokka"]').click()
      await page
        .locator(".agent-runtime-dialog")
        .getByRole("button", { name: /^Turn off Quokka/ })
        .click()
      await page.getByText("Turning off…").waitFor()
    },
    sources: [
      "src/desktop/settings/ui/agent-runtimes-tab.tsx",
      "src/desktop/settings/fixture/agent-runtimes-fixture.tsx",
    ],
  },
  {
    name: "settings-agents-enable",
    page: "/settings-preview.html?view=agents&catalog=off",
    ready: '[data-agent-runtime="quokka"]',
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await page.locator('[data-agent-runtime="quokka"]').click()
      await page.locator(".agent-runtime-dialog").waitFor()
    },
    sources: ["src/desktop/settings/ui/agent-runtimes-tab.tsx"],
  },
  {
    name: "settings-agents-enable-changed",
    page: "/settings-preview.html?view=agents&catalog=changed",
    ready: '[data-agent-runtime="quokka"]',
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await page.locator('[data-agent-runtime="quokka"]').click()
      await page
        .locator(".agent-runtime-dialog")
        .getByRole("button", { name: "Enable" })
        .click()
      await page.getByText("Its command changed. Enable it again.").waitFor()
    },
    sources: ["src/desktop/settings/ui/agent-runtimes-tab.tsx"],
  },
  {
    name: "settings-agents-enable-member",
    page: "/settings-preview.html?view=agents&catalog=member",
    ready: '[data-agent-runtime="quokka"]',
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await page.locator('[data-agent-runtime="quokka"]').click()
      await page
        .locator(".agent-runtime-dialog")
        .getByRole("button", { name: "Enable" })
        .click()
      await page.getByText("Only an admin can enable it.").waitFor()
    },
    sources: ["src/desktop/settings/ui/agent-runtimes-tab.tsx"],
  },
  {
    name: "settings-accounts",
    page: "/settings-preview.html?view=accounts",
    ready: '[data-nessa-cloud="sign-in"]',
    size: { width: 1440, height: 900 },
    sources: [
      "src/desktop/settings/ui/accounts-tab.tsx",
      "src/desktop/settings/ui/nessa-cloud-row.tsx",
      "src/desktop/settings/ui/nessa-cloud-row.css",
      "src/desktop/settings/ui/agent37-row.tsx",
      "src/desktop/settings/ui/github-row.tsx",
      "src/desktop/settings/ui/settings-wiring.tsx",
    ],
  },
  {
    name: "settings-accounts-open",
    page: "/settings-preview.html?view=accounts-open",
    ready: '[data-github-state="connected"]',
    size: { width: 1440, height: 1200 },
    sources: [
      "src/desktop/settings/ui/accounts-tab.tsx",
      "src/desktop/settings/ui/github-row.tsx",
      "src/desktop/settings/ui/item-row.css",
      "src/desktop/settings/ui/service-mark.",
      "src/desktop/ui/mark-tile.",
    ],
  },
  {
    name: "settings-accounts-connect-agent37",
    page: "/settings-preview.html?view=accounts-open",
    ready: '[data-agent37-state="disconnected"]',
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await page.locator('[data-agent37-action="connect"]').click()
      await page.locator("[data-agent37-dialog]").waitFor()
    },
    sources: [
      "src/desktop/settings/ui/agent37-row.tsx",
      "src/desktop/settings/ui/connect-dialog.",
      "src/desktop/settings/ui/service-mark.",
    ],
  },
  {
    name: "settings-accounts-connect-voice-refused",
    page: "/settings-preview.html?view=accounts-open",
    ready: '[data-setting="voice"] button:enabled',
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await page.locator('[data-setting="voice"] button').click()
      await page.locator('[data-voice-key="input"]').fill("sk-refused")
      await page.locator('[data-voice-key="save"]').click()
      await page.locator('[data-voice-key="dialog"]').getByRole("alert").waitFor()
    },
    sources: [
      "src/desktop/settings/ui/voice-key-dialog.tsx",
      "src/desktop/settings/ui/voice-key-row.tsx",
      "src/desktop/settings/ui/connect-dialog.",
      "src/desktop/settings/ui/service-mark.",
    ],
  },
  {
    name: "settings-accounts-clouds",
    page: "/settings-preview.html?view=accounts-clouds",
    ready: '[data-setting="cloud-choice"]',
    size: { width: 1440, height: 1200 },
    sources: [
      "src/desktop/settings/ui/accounts-tab.tsx",
      "src/desktop/clouds/ui/default-cloud-row.tsx",
      "src/desktop/settings/ui/rented-machines-rows.tsx",
    ],
  },
  {
    name: "settings-accounts-connect-away-key",
    page: "/settings-preview.html?view=accounts",
    ready: '[data-away-key="missing"]',
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await page.locator('[data-away-key-action="add"]').click()
      await page.locator("[data-away-key-dialog]").waitFor()
    },
    sources: ["src/desktop/settings/ui/away-key-rows.tsx"],
  },
  {
    name: "settings-accounts-connect-away-key-narrow",
    page: "/settings-preview.html?view=accounts",
    ready: '[data-away-key="missing"]',
    size: { width: 480, height: 900 },
    open: async (page) => {
      await page.locator('[data-away-key-action="add"]').click()
      await page.locator("[data-away-key-dialog]").waitFor()
    },
    sources: ["src/desktop/settings/ui/away-key-rows.tsx"],
  },
  {
    name: "settings-accounts-connect-lambda",
    page: "/settings-preview.html?view=accounts",
    ready: '[data-setting="lambda"][data-compute-state="disconnected"]',
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await page
        .locator('[data-setting="lambda"] [data-compute-action="connect"]')
        .click()
      await page.locator('[data-compute-dialog="lambda"]').waitFor()
    },
    sources: [
      "src/desktop/settings/ui/rented-machines-rows.tsx",
      "src/desktop/settings/ui/connect-cloud-dialog.tsx",
    ],
  },
  {
    name: "settings-accounts-connect-modal",
    page: "/settings-preview.html?view=accounts",
    ready: '[data-setting="modal"][data-compute-state="disconnected"]',
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await page.locator('[data-setting="modal"] [data-compute-action="connect"]').click()
      await page.locator('[data-compute-dialog="modal"]').waitFor()
    },
    sources: [
      "src/desktop/settings/ui/rented-machines-rows.tsx",
      "src/desktop/settings/ui/connect-cloud-dialog.tsx",
    ],
  },
  {
    name: "settings-accounts-connect-modal-narrow",
    page: "/settings-preview.html?view=accounts",
    ready: '[data-setting="modal"][data-compute-state="disconnected"]',
    size: { width: 480, height: 900 },
    open: async (page) => {
      await page.locator('[data-setting="modal"] [data-compute-action="connect"]').click()
      await page.locator('[data-compute-dialog="modal"]').waitFor()
    },
    sources: [
      "src/desktop/settings/ui/rented-machines-rows.tsx",
      "src/desktop/settings/ui/connect-cloud-dialog.tsx",
    ],
  },
  {
    name: "settings-accounts-stop-machines",
    page: "/settings-preview.html?view=accounts-clouds",
    ready: "[data-compute-group]",
    size: { width: 1440, height: 1200 },
    open: async (page) => {
      await page.locator('[data-compute-action="stop"]').click()
      await page.locator("[data-compute-question]").waitFor()
    },
    sources: ["src/desktop/settings/ui/rented-machines-rows.tsx"],
  },
  {
    name: "settings-mcp-dialog",
    page: "/settings-preview.html?view=mcp",
    ready: ".settings-server-add-button",
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await page.locator(".settings-server-add-button").click()
      await page.locator(".settings-mcp-dialog").waitFor()
    },
    sources: ["src/desktop/settings/ui/integrations-tab.tsx"],
  },
  {
    name: "settings-privacy",
    page: "/settings-preview.html?view=privacy",
    ready: '[data-section="access"] .settings-button',
    size: { width: 1440, height: 900 },
    sources: [
      "src/desktop/settings/ui/privacy-tab.tsx",
      "src/desktop/settings/ui/native-hooks-rows.tsx",
      "src/desktop/settings/ui/permission-rule-rows.tsx",
    ],
  },
  {
    name: "settings-privacy-grants",
    page: "/settings-preview.html?view=privacy",
    ready: '[data-permission="screen-recording"] .settings-button',
    size: { width: 1440, height: 900 },
    sources: [
      "src/desktop/settings/ui/privacy-tab.tsx",
      "src/desktop/permissions/ui/permission-grant-rows.tsx",
      "src/desktop/permissions/ui/permission-grants-context.tsx",
      "src/desktop/permissions/fixture/preview-grants.ts",
    ],
  },
  {
    name: "settings-advanced",
    page: "/settings-preview.html?view=advanced",
    ready: '[data-section="mode"]',
    size: { width: 1440, height: 900 },
    sources: [
      "src/desktop/settings/ui/advanced-tab.tsx",
      "src/desktop/settings/ui/setup-tab.tsx",
      "src/desktop/settings/ui/launch-source-rows.tsx",
    ],
  },
  {
    name: "settings-nessa-cloud-sign-in-elsewhere",
    page: "/settings-preview.html?view=accounts&signIn=elsewhere",
    ready: '[data-nessa-cloud="cancel"]',
    size: { width: 1440, height: 900 },
    sources: ["src/desktop/settings/ui/nessa-cloud-row.tsx"],
  },
  {
    name: "settings-nessa-cloud-sign-in-overtaken",
    page: "/settings-preview.html?view=accounts&signIn=overtaken",
    ready: '[data-nessa-cloud="sign-in"]',
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await page.locator('[data-nessa-cloud="sign-in"]').click()
      await page.locator('[data-nessa-cloud="continue"]').click()
      await page.locator('[data-nessa-cloud="waiting"]').waitFor()
    },
    sources: ["src/desktop/settings/ui/nessa-cloud-sign-in-dialog.tsx"],
  },
  {
    name: "settings-nessa-cloud-sign-in",
    page: "/settings-preview.html?view=accounts",
    ready: '[data-nessa-cloud="sign-in"]',
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await page.locator('[data-nessa-cloud="sign-in"]').click()
      await page.locator('[data-nessa-cloud="dialog"]').waitFor()
    },
    sources: [
      "src/desktop/settings/ui/nessa-cloud-sign-in-dialog.tsx",
      "src/desktop/settings/ui/nessa-cloud-row.css",
    ],
  },
  {
    name: "settings-webhooks",
    page: "/settings-preview.html?view=webhooks",
    ready: '[data-webhooks="open-create"]',
    size: { width: 1440, height: 900 },
    sources: [
      "src/desktop/settings/ui/webhooks-tab.tsx",
      "src/desktop/settings/ui/webhooks-tab.css",
      "src/desktop/settings/ui/settings-wiring.tsx",
    ],
  },
  {
    name: "settings-webhooks-empty",
    page: "/settings-preview.html?view=webhooks-empty",
    ready: '[data-webhooks="connect-github"]',
    size: { width: 1440, height: 900 },
    sources: ["src/desktop/settings/ui/webhooks-tab.tsx"],
  },
  {
    name: "settings-webhook-app-menu",
    page: "/settings-preview.html?view=webhooks",
    ready: '[data-webhooks="open-create"]',
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await page.locator('[data-webhooks="more-hook_preview_app"]').click()
      await page.locator('[data-webhooks="configure-hook_preview_app"]').waitFor()
    },
    sources: ["src/desktop/settings/ui/webhooks-tab.tsx"],
  },
  {
    name: "settings-browser",
    page: "/settings-preview.html?view=browser",
    ready: '[aria-label="Search with: Google"]',
    size: { width: 1440, height: 900 },
    sources: ["src/desktop/settings/ui/browser-settings.tsx"],
  },
  {
    name: "settings-browser-helpers",
    page: "/settings-preview.html?view=browser",
    ready: '[aria-label="Search with: Google"]',
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await page.addInitScript(() => {
        let callbacks = 0
        window.__TAURI_INTERNALS__ = {
          transformCallback: () => ++callbacks,
          invoke: (command, args) => {
            if (command !== "browser_profile")
              return Promise.reject(new Error(`no host for ${command}`))
            if (args.query.kind === "helpers")
              return Promise.resolve({
                kind: "helpers",
                helpers: [
                  { hosts: ["sso.example.com"], state: "ready" },
                  { hosts: ["login.example.org", "id.example.org"], state: "missing" },
                  { hosts: ["auth.example.net"], state: "failed" },
                ],
              })
            return Promise.resolve({ kind: "kept" })
          },
        }
      })
      const dark = await page.evaluate(() =>
        document.documentElement.classList.contains("dark"),
      )
      await page.reload()
      await page.evaluate(
        (on) => document.documentElement.classList.toggle("dark", on),
        dark,
      )
      await page.locator("[data-cookie-helper]").nth(2).waitFor()
    },
    sources: ["src/desktop/settings/ui/browser-settings.tsx"],
  },
  {
    name: "settings-webhooks-disconnected",
    page: "/settings-preview.html?view=webhooks-disconnected",
    ready: '[data-webhooks="sign-in"]',
    size: { width: 1440, height: 900 },
    sources: [
      "src/desktop/settings/ui/webhooks-tab.tsx",
      "src/desktop/settings/ui/webhooks-tab.css",
    ],
  },
  {
    name: "settings-webhook-create",
    page: "/settings-preview.html?view=webhooks",
    ready: '[data-webhooks="open-create"]',
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await page.locator('[data-webhooks="open-create"]').click()
      await page.locator('[data-webhooks="create-dialog"]').waitFor()
    },
    sources: [
      "src/desktop/settings/ui/webhook-create-dialog.tsx",
      "src/desktop/settings/ui/webhooks-tab.css",
    ],
  },
  {
    name: "settings-webhook-made",
    page: "/settings-preview.html?view=webhooks",
    ready: '[data-webhooks="open-create"]',
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await page.locator('[data-webhooks="open-create"]').click()
      await page.locator('[data-webhooks="label-input"]').fill("GitHub PR alerts")
      await page.locator('[data-webhooks="submit-create"]').click()
      await page.locator('[data-webhooks="created-secret"]').waitFor()
    },
    sources: [
      "src/desktop/settings/ui/webhook-create-dialog.tsx",
      "src/desktop/settings/ui/webhooks-tab.css",
    ],
  },
  {
    name: "settings-webhook-secret",
    page: "/settings-preview.html?view=webhooks",
    ready: '[data-webhooks="open-create"]',
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await page.locator('[data-webhooks="more-hook_preview_stripe"]').click()
      await page.locator('[data-webhooks="secret-hook_preview_stripe"]').click()
      await page.locator('[data-webhooks="secret-input"]').waitFor()
    },
    sources: [
      "src/desktop/settings/ui/webhook-create-dialog.tsx",
      "src/desktop/settings/ui/webhooks-tab.css",
    ],
  },
  {
    name: "settings-plugins-app",
    page: "/settings-preview.html?view=plugins",
    ready: '[data-plugin="app:student-workspace"]',
    size: { width: 1440, height: 900 },
    open: openStudentApp,
    sources: [
      "src/desktop/installed-apps/ui/app-settings.tsx",
      "src/desktop/installed-apps/ui/use-app-changes.ts",
      "src/desktop/installed-apps/model/app-changes.ts",
      "src/desktop/settings/ui/plugins-tab.tsx",
      "src/desktop/settings/ui/plugins-tab.css",
    ],
  },
  {
    name: "settings-plugins-app-unread",
    page: "/settings-preview.html?view=plugins&apps=unread",
    ready: '[data-plugin="app:student-workspace"]',
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await page
        .locator('[data-plugin="app:student-workspace"] [data-slot="plugin-tile"]')
        .click()
      await page.locator('[data-app-permissions="unread"]').waitFor()
    },
    sources: [
      "src/desktop/installed-apps/ui/app-settings.tsx",
      "src/desktop/installed-apps/ui/app-permissions.",
      "src/desktop/installed-apps/ui/use-app-permissions.ts",
    ],
  },
  {
    name: "settings-plugins-app-unfinished",
    page: "/settings-preview.html?view=plugins&apps=unfinished",
    ready: '[data-plugin="app:student-workspace"]',
    size: { width: 1440, height: 900 },
    open: openStudentApp,
    sources: [
      "src/desktop/installed-apps/ui/app-settings.tsx",
      "src/desktop/installed-apps/model/setup-sheet.ts",
      "src/desktop/settings/ui/plugins-tab.css",
    ],
  },
  {
    name: "settings-plugins-uninstall",
    page: "/settings-preview.html?view=plugins",
    ready: '[data-plugin="app:student-workspace"]',
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await openStudentApp(page)
      await page.locator("[data-installed-app-uninstall]").click()
      await page.locator("[data-uninstall-app]").waitFor()
    },
    sources: ["src/desktop/installed-apps/ui/app-settings.tsx"],
  },
  {
    name: "settings-outside-key",
    page: "/settings-preview.html?view=outside-apps",
    ready: "[data-outside-key-open]:not([disabled])",
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await page.locator("[data-outside-key-open]").click()
      await page.locator("[data-outside-key-name]").fill("my-dashboard")
      await page.locator("[data-outside-key-make]").click()
      await page.locator("[data-outside-key-secret]").waitFor()
    },
    sources: [
      "src/desktop/installed-apps/ui/outside-apps.tsx",
      "src/desktop/installed-apps/ui/installed-apps-context.tsx",
      "src/desktop/settings/fixture/preview.tsx",
      "src/desktop/settings/ui/settings.css",
    ],
  },
  {
    name: "settings-accounts-locked-voice",
    page: "/settings-preview.html?view=accounts",
    ready: '[data-setting="voice"] button:not([disabled])',
    size: { width: 1440, height: 900 },
    sources: [
      "src/desktop/settings/ui/voice-key-row.tsx",
      "src/desktop/voice/adapters/voice-gateway.ts",
      "src/desktop/settings/fixture/preview.tsx",
    ],
  },
  {
    name: "settings-webhook-revoke",
    page: "/settings-preview.html?view=webhooks",
    ready: '[data-webhooks="more-hook_preview_github"]',
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await page.locator('[data-webhooks="more-hook_preview_github"]').click()
      await page.locator('[data-webhooks="revoke-hook_preview_github"]').click()
      await page.locator('[data-webhooks="revoke-dialog"]').waitFor()
    },
    sources: [
      "src/desktop/settings/ui/webhooks-tab.tsx",
      "src/desktop/settings/ui/webhooks-tab.css",
    ],
  },
  {
    name: "settings-people",
    page: "/settings-preview.html?view=people",
    ready: "[data-people-page]",
    size: { width: 1440, height: 900 },
    sources: [
      "src/desktop/settings/ui/people-tab.tsx",
      "src/desktop/teams/ui/people-page.tsx",
      "src/desktop/teams/ui/teams.css",
      "src/desktop/settings/fixture/preview.tsx",
    ],
  },
  {
    name: "settings-spaces-alone",
    page: "/settings-preview.html?view=spaces",
    ready: "[data-space]",
    size: { width: 1440, height: 900 },
    sources: [
      "src/desktop/settings/ui/spaces-tab.tsx",
      "src/desktop/settings/ui/settings-layout.tsx",
      "src/desktop/settings/ui/settings-controls.tsx",
      "src/desktop/settings/model/belonging.ts",
      "src/desktop/settings/ui/belonging-context.tsx",
      "src/desktop/settings/ui/settings.css",
      "src/desktop/settings/fixture/preview.tsx",
    ],
  },
  {
    name: "settings-spaces",
    page: "/settings-preview.html?view=spaces&teams=several",
    ready: "[data-team-server]",
    size: { width: 1440, height: 900 },
    sources: [
      "src/desktop/org-link/",
      "src/desktop/settings/ui/spaces-tab.tsx",
      "src/desktop/workspace/ui/workspace-menu.tsx",
      "src/desktop/workspace/ui/workspace-menu.css",
      "src/desktop/settings/fixture/environments-fixture.ts",
      "src/desktop/settings/ui/environments-provider.tsx",
    ],
  },
  {
    name: "settings-team-picker",
    page: "/settings-preview.html?view=people&teams=several",
    ready: "[data-people-page]",
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await page.locator("button[data-settings-team]").click()
      await page.locator("[data-workspace-option]").first().waitFor()
    },
    sources: [
      "src/desktop/settings/ui/team-picker.tsx",
      "src/desktop/workspace/ui/workspace-menu.tsx",
      "src/desktop/workspace/ui/workspace-menu.css",
    ],
  },
  {
    name: "settings-usage-names-gone",
    page: "/settings-preview.html?view=people",
    ready: "[data-people-page]",
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await page.locator(".settings-nav-item", { hasText: "Usage and limits" }).click()
      await page.getByText("Deleted group").waitFor()
    },
    sources: [
      "src/desktop/settings/ui/usage-tab.tsx",
      "src/desktop/settings/model/scope-name.ts",
      "src/desktop/settings/fixture/preview.tsx",
    ],
  },
  {
    name: "settings-usage-alone",
    page: "/settings-preview.html?view=spaces",
    ready: "[data-space]",
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await page.locator(".settings-nav-item", { hasText: "Usage and limits" }).click()
      await page.locator("[data-usage-total]").waitFor()
    },
    sources: [
      "src/desktop/settings/ui/usage-tab.tsx",
      "src/desktop/settings/fixture/preview.tsx",
    ],
  },
  {
    name: "settings-people-invited",
    page: "/settings-preview.html?view=people",
    ready: "[data-people-page]",
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await page.getByText("Invited", { exact: false }).first().click()
      await page.locator("[data-invite-row]").first().waitFor()
    },
    sources: [
      "src/desktop/teams/ui/invites-section.tsx",
      "src/desktop/teams/ui/people-page.tsx",
    ],
  },
  {
    name: "settings-people-rename",
    page: "/settings-preview.html?view=people",
    ready: "[data-people-page]",
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await page
        .getByRole("button", { name: /^Actions for / })
        .nth(1)
        .click()
      await page.getByRole("menuitem", { name: "Rename" }).click()
      await page.getByRole("textbox", { name: "Person's name" }).waitFor()
    },
    sources: [
      "src/desktop/teams/ui/people-page.tsx",
      "src/desktop/teams/ui/person-actions.tsx",
    ],
  },
  {
    name: "settings-teams",
    page: "/settings-preview.html?view=people",
    ready: "[data-people-page]",
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await page.locator(".settings-nav-item", { hasText: "Groups" }).click()
      await page.locator(".teams-list").waitFor()
    },
    sources: [
      "src/desktop/settings/ui/teams-tab.tsx",
      "src/desktop/teams/ui/teams-list.tsx",
    ],
  },
  {
    name: "settings-organization",
    page: "/settings-preview.html?view=people",
    ready: "[data-people-page]",
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await page.locator(".settings-nav-item", { hasText: "Details" }).click()
      await page.locator("[data-model-keys] [data-model-key]").first().waitFor()
    },
    sources: [
      "src/desktop/settings/ui/organization-tab.tsx",
      "src/desktop/settings/ui/use-team-accounts.tsx",
      "src/desktop/teams/ui/owns-section.tsx",
    ],
  },
  {
    name: "settings-organization-join",
    page: "/settings-preview.html?view=people&enterprise=alone",
    ready: "[data-people-page]",
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await page.locator(".settings-nav-item", { hasText: "Details" }).click()
      await page.getByRole("button", { name: "Join a company…" }).waitFor()
    },
    sources: [
      "src/desktop/settings/ui/organization-tab.tsx",
      "src/desktop/settings/enterprise/ui/admin-sections.tsx",
      "src/desktop/settings/enterprise/fixture/preview-alone.ts",
    ],
  },
  {
    name: "settings-teams-add-people",
    page: "/settings-preview.html?view=people",
    ready: "[data-people-page]",
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await page.locator(".settings-nav-item", { hasText: "Groups" }).click()
      await page.getByRole("button", { name: "Engineering" }).click()
      await page.locator('button[aria-label="Add people"]').click()
      await page.locator(".teams-dialog").waitFor()
    },
    sources: [
      "src/desktop/teams/ui/add-people-dialog.tsx",
      "src/desktop/teams/ui/team-page.tsx",
      "src/desktop/settings/ui/teams-tab.tsx",
    ],
  },
  {
    name: "settings-teams-add-people-unmanaged",
    page: "/settings-preview.html?view=people-idp",
    ready: "[data-people-page]",
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await page.locator(".settings-nav-item", { hasText: "Groups" }).click()
      await page.getByRole("button", { name: "Engineering" }).click()
      await page.locator('button[aria-label="Add people"]').click()
      await page.locator(".teams-dialog").waitFor()
      await page.locator('input[aria-label="Find someone"]').fill("zzz-no-match")
      await page.locator(".teams-picker-empty").waitFor()
    },
    sources: [
      "src/desktop/teams/ui/add-people-dialog.tsx",
      "src/desktop/teams/ui/team-page.tsx",
      "src/desktop/settings/ui/teams-tab.tsx",
      "src/desktop/teams/ui/teams.css",
    ],
  },
  {
    name: "settings-enterprise-mock",
    page: "/enterprise-mock-preview.html?bare=1&scenario=admin&view=home",
    ready: ".enterprise-page",
    size: { width: 1000, height: 900 },
    sources: [
      "src/desktop/settings/enterprise/mock/ui/enterprise-settings.tsx",
      "src/desktop/settings/enterprise/mock/ui/parts.tsx",
      "src/desktop/settings/enterprise/mock/ui/enterprise-mock.css",
      "src/desktop/settings/enterprise/mock/model/enterprise-mock.ts",
      "src/desktop/settings/enterprise/mock/model/enterprise-fixture.ts",
      "src/desktop/settings/enterprise/mock/fixture/preview.tsx",
      "src/desktop/settings/enterprise/mock/fixture/preview.css",
      "src/desktop/settings/enterprise/mock/enterprise-mock.states.tsx",
      "enterprise-mock-preview.html",
    ],
  },
  {
    name: "settings-enterprise-mock-org",
    page: "/enterprise-mock-preview.html?bare=1&scenario=admin&view=org",
    ready: ".enterprise-page",
    size: { width: 1000, height: 900 },
    sources: [
      "src/desktop/settings/enterprise/mock/ui/enterprise-settings.tsx",
      "src/desktop/settings/enterprise/mock/ui/parts.tsx",
      "src/desktop/settings/enterprise/mock/ui/enterprise-mock.css",
      "src/desktop/settings/enterprise/mock/model/enterprise-mock.ts",
      "src/desktop/settings/enterprise/mock/model/enterprise-fixture.ts",
      "src/desktop/settings/enterprise/mock/fixture/preview.tsx",
      "src/desktop/settings/enterprise/mock/fixture/preview.css",
      "src/desktop/settings/enterprise/mock/enterprise-mock.states.tsx",
      "enterprise-mock-preview.html",
    ],
  },
  {
    name: "settings-enterprise-mock-share",
    page: "/enterprise-mock-preview.html?bare=1&scenario=admin&view=share",
    ready: ".shares-dialog",
    size: { width: 1000, height: 900 },
    sources: [
      "src/desktop/settings/enterprise/mock/ui/share-across.tsx",
      "src/desktop/settings/enterprise/mock/ui/enterprise-mock.css",
      "src/desktop/settings/enterprise/mock/model/enterprise-mock.ts",
      "src/desktop/settings/enterprise/mock/enterprise-mock.states.tsx",
      "src/desktop/settings/enterprise/mock/ui/dialogs.tsx",
    ],
  },
  {
    name: "settings-enterprise-mock-share-paused",
    page: "/enterprise-mock-preview.html?bare=1&scenario=stale&view=share",
    ready: ".shares-dialog",
    size: { width: 1000, height: 900 },
    sources: [
      "src/desktop/settings/enterprise/mock/ui/share-across.tsx",
      "src/desktop/settings/enterprise/mock/ui/enterprise-mock.css",
      "src/desktop/settings/enterprise/mock/model/enterprise-mock.ts",
      "src/desktop/settings/enterprise/mock/enterprise-mock.states.tsx",
    ],
  },
]
