import { gatewayHost } from "../../../src/desktop-host.mjs"
import {
  narrowCardFindings,
  readCardParts,
  css,
  appPaneSources,
  openAppPane,
  appPickSources,
  openAppPick,
  appHomeSources,
  appHome,
  appChatsScreens,
} from "../shared.mjs"

export const screens = [
  {
    name: "app-pane",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1280, height: 800 },
    open: async (page) => {
      await openAppPane(page, "Results of the spring")
      await page.locator(".sidebar-mounted-app").hover()
    },
    sources: [
      ...appPaneSources,
      "src/desktop/installed-apps/ui/mounted-app-rows.tsx",
      "src/desktop/installed-apps/ui/mounted-app-menu.tsx",
    ],
  },
  {
    name: "app-folder-pick",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1280, height: 800 },
    open: (page) =>
      openAppPick(page, "Choose a folder", '[data-folder-window] [role="option"]'),
    sources: [...appPickSources, "src/desktop/folder-picker/"],
  },
  {
    name: "app-folder-pick-path",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1280, height: 800 },
    open: async (page) => {
      await openAppPick(page, "Choose a folder", '[data-folder-window] [role="option"]')
      await page.getByRole("button", { name: "As icons" }).click()
      await page.locator("[data-folder-here]").click()
      await page.getByRole("textbox", { name: "Path of the folder" }).fill("~/nowhere")
      await page.keyboard.press("Enter")
      await page.locator(".folder-typed[aria-invalid]").waitFor()
    },
    sources: ["src/desktop/folder-picker/"],
  },
  {
    name: "app-model-pick",
    page: "/desktop.html",
    ready: css.workspace,
    scope: '[data-slot="model-level-picker-list"]',
    size: { width: 1280, height: 800 },
    open: (page) =>
      openAppPick(page, "Choose a model", '[data-slot="model-level-picker-row"]'),
    sources: [
      ...appPickSources,
      "src/desktop/installed-apps/ui/choose-model.tsx",
      "src/desktop/ui/catalogue-model-picker.tsx",
    ],
  },
  ...[
    ["app-account-pick-boat", "boat", 1280],
    ["app-account-pick-boat-waiting", "boat-waiting", 1280],
    ["app-account-pick-boat-unread", "boat-unread", 480],
    ["app-account-pick-lambda", "lambda", 1280],
  ].map(([name, state, width]) => ({
    name,
    page: `/__lightbox/?state=settings-connect-an-account--${state}`,
    ready: '[role="dialog"]',
    size: { width, height: 800 },
    sources: [
      "src/desktop/settings/ui/connect-account.",
      "src/desktop/settings/ui/connect-cloud-dialog.tsx",
      "src/desktop/settings/ui/boat-row.tsx",
      "src/desktop/installed-apps/ui/app-pick.tsx",
    ],
  })),
  {
    name: "app-pane-narrow",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 940, height: 700 },
    open: (page) => openAppPane(page, "Results of the spring"),
    sources: appPaneSources,
  },
  {
    name: "app-home",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1280, height: 800 },
    open: async (page) => {
      await appHome(page)
    },
    sources: appHomeSources,
  },
  {
    name: "app-home-no-sidebar",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1280, height: 800 },
    open: async (page) => {
      await appHome(page)
      await page.keyboard.press("ControlOrMeta+B")
    },
    sources: appHomeSources,
  },
  ...appChatsScreens,
  {
    name: "apps-mounted-app-ready",
    page: "/__lightbox/?state=apps-mounted-app--ready",
    ready: "[data-mounted-app-frame]",
    size: { width: 1280, height: 800 },
    open: async (page) => {
      for (let tries = 0; tries < 100; tries += 1) {
        for (const frame of page.frames()) {
          if (frame === page.mainFrame()) continue
          const shown = await frame
            .evaluate(() => (document.body?.innerText ?? "").trim().length)
            .catch(() => 0)
          if (shown > 0) return
        }
        await page.waitForTimeout(100)
      }
      throw new Error("the mounted app drew nothing")
    },
    sources: ["src/desktop/installed-apps/ui/mounted-app-page.states.tsx"],
  },
  {
    name: "apps-mounted-app-stopped",
    page: "/__lightbox/?state=apps-mounted-app--took-keyboard",
    ready: "[data-mounted-app-frame]",
    size: { width: 1280, height: 800 },
    open: async (page) => {
      const input = page
        .frameLocator("[data-mounted-app-frame]")
        .frameLocator("iframe")
        .locator("input")
      await input.click()
      await page.getByRole("heading").first().click()
      await page.locator('[data-mounted-app-state="took_keyboard"]').waitFor()
    },
    sources: ["src/desktop/installed-apps/ui/mounted-app-page.states.tsx"],
  },
  ...[
    "rows",
    "finished",
    "stuck",
    "many-tool-calls",
    "rules",
    "steers",
    "sending-steers",
    "not-read",
  ].map((state) => ({
    name: `scorecard-${state}`,
    page: `/__lightbox/?state=chats-scorecard--${state}`,
    ready: state === "rows" ? ".chat-context-section" : ".scorecard-view",
    size: { width: 1800, height: 1000 },
    scope: state === "rows" ? ".chat-context-section" : ".scorecard-view",
    open: async (page) => {
      await page.getByText(/^Drawn in/).waitFor()
    },
    sources: ["src/desktop/scorecard/"],
  })),
  {
    name: "setup-handoff-not-saved",
    page: "/__lightbox/?state=onboarding-setup-gate--handoff-failed-screens--setup-not-saved-true",
    ready: '.nessa-setup-sheet [data-slot="empty-state"]',
    size: { width: 1800, height: 1000 },
    scope: ".nessa-setup-sheet",
    sources: [
      "src/onboarding/fixture/preview.states.tsx",
      "src/onboarding/ui/setup-gate.tsx",
      "src/onboarding/application/setup-recovery.ts",
    ],
  },
  {
    name: "setup-handoff-close-failed",
    page: "/__lightbox/?state=onboarding-setup-gate--handoff-failed-screens--window-would-not-close-false",
    ready: '.nessa-setup-sheet [data-slot="empty-state"]',
    size: { width: 1800, height: 1000 },
    scope: ".nessa-setup-sheet",
    sources: [
      "src/onboarding/fixture/preview.states.tsx",
      "src/onboarding/ui/setup-gate.tsx",
      "src/onboarding/application/setup-recovery.ts",
    ],
  },
  {
    name: "app-setup-sheet-small-app",
    page: "/__lightbox/?state=apps-setup-sheet--small-app",
    ready: "[data-setup-sheet]",
    size: { width: 1280, height: 860 },
    sources: [
      "src/desktop/installed-apps/ui/ask-cards.",
      "src/desktop/installed-apps/ui/setup-sheet.tsx",
      "src/desktop/installed-apps/ui/setup-sheet.css",
      "src/desktop/installed-apps/ui/setup-sheet.states.tsx",
      "src/desktop/installed-apps/model/setup-sheet.ts",
    ],
  },
  {
    name: "app-setup-sheet-big-app",
    page: "/__lightbox/?state=apps-setup-sheet--big-app",
    ready: "[data-setup-sheet]",
    size: { width: 1280, height: 860 },
    sources: [
      "src/desktop/installed-apps/ui/ask-cards.",
      "src/desktop/installed-apps/ui/setup-sheet.tsx",
      "src/desktop/installed-apps/ui/setup-sheet.css",
      "src/desktop/installed-apps/ui/setup-sheet.states.tsx",
      "src/desktop/installed-apps/model/setup-sheet.ts",
    ],
  },
  {
    name: "app-setup-sheet-changes-agents",
    page: "/__lightbox/?state=apps-setup-sheet--changes-agents",
    ready: "[data-setup-sheet]",
    size: { width: 1280, height: 860 },
    sources: [
      "src/desktop/installed-apps/ui/ask-cards.",
      "src/desktop/installed-apps/ui/setup-sheet.tsx",
      "src/desktop/installed-apps/ui/setup-sheet.css",
      "src/desktop/installed-apps/ui/setup-sheet.states.tsx",
      "src/desktop/installed-apps/model/setup-sheet.ts",
    ],
  },
  {
    name: "app-setup-sheet-changes-projects",
    page: "/__lightbox/?state=apps-setup-sheet--changes-projects",
    ready: "[data-setup-sheet]",
    size: { width: 1280, height: 860 },
    sources: [
      "src/desktop/installed-apps/ui/ask-cards.",
      "src/desktop/installed-apps/ui/setup-sheet.tsx",
      "src/desktop/installed-apps/ui/setup-sheet.css",
      "src/desktop/installed-apps/ui/setup-sheet.states.tsx",
      "src/desktop/installed-apps/model/setup-sheet.ts",
    ],
  },
  {
    name: "app-setup-sheet-allows-everything",
    page: "/__lightbox/?state=apps-setup-sheet--allows-everything",
    ready: "[data-setup-sheet]",
    size: { width: 1280, height: 860 },
    sources: [
      "src/desktop/installed-apps/ui/ask-cards.",
      "src/desktop/installed-apps/ui/setup-sheet.tsx",
      "src/desktop/installed-apps/ui/setup-sheet.css",
      "src/desktop/installed-apps/ui/setup-sheet.states.tsx",
      "src/desktop/installed-apps/model/setup-sheet.ts",
    ],
  },
  {
    name: "app-setup-sheet-unknown-ask",
    page: "/__lightbox/?state=apps-setup-sheet--unknown-ask",
    ready: "[data-setup-sheet]",
    size: { width: 1280, height: 860 },
    sources: [
      "src/desktop/installed-apps/ui/ask-cards.",
      "src/desktop/installed-apps/ui/setup-sheet.tsx",
      "src/desktop/installed-apps/ui/setup-sheet.css",
      "src/desktop/installed-apps/ui/setup-sheet.states.tsx",
      "src/desktop/installed-apps/model/setup-sheet.ts",
    ],
  },
  {
    name: "app-setup-sheet-update",
    page: "/__lightbox/?state=apps-setup-sheet--update-asks-again",
    ready: "[data-setup-sheet]",
    size: { width: 1280, height: 860 },
    sources: [
      "src/desktop/installed-apps/ui/ask-cards.",
      "src/desktop/installed-apps/ui/setup-sheet.tsx",
      "src/desktop/installed-apps/ui/setup-sheet.css",
      "src/desktop/installed-apps/ui/setup-sheet.states.tsx",
      "src/desktop/installed-apps/model/setup-sheet.ts",
    ],
  },
  {
    name: "app-setup-sheet-group-apart",
    page: "/__lightbox/?state=apps-setup-sheet--update-group-apart",
    ready: "[data-setup-sheet]",
    size: { width: 1280, height: 860 },
    sources: [
      "src/desktop/installed-apps/ui/ask-cards.",
      "src/desktop/installed-apps/ui/setup-sheet.tsx",
      "src/desktop/installed-apps/ui/setup-sheet.css",
      "src/desktop/installed-apps/ui/setup-sheet.states.tsx",
      "src/desktop/installed-apps/model/setup-sheet.ts",
    ],
  },
  {
    name: "app-setup-sheet-lends-tools",
    page: "/__lightbox/?state=apps-setup-sheet--lends-tools",
    ready: "[data-setup-sheet]",
    size: { width: 1280, height: 860 },
    sources: [
      "src/desktop/installed-apps/ui/ask-cards.",
      "src/desktop/installed-apps/ui/setup-sheet.tsx",
      "src/desktop/installed-apps/ui/setup-sheet.css",
      "src/desktop/installed-apps/ui/setup-sheet.states.tsx",
      "src/desktop/installed-apps/model/setup-sheet.ts",
    ],
  },
  {
    name: "app-setup-sheet-lends-many-tools",
    page: "/__lightbox/?state=apps-setup-sheet--lends-many-tools",
    ready: "[data-setup-sheet]",
    size: { width: 1280, height: 860 },
    sources: [
      "src/desktop/installed-apps/ui/ask-cards.",
      "src/desktop/installed-apps/ui/setup-sheet.tsx",
      "src/desktop/installed-apps/ui/setup-sheet.css",
      "src/desktop/installed-apps/ui/setup-sheet.states.tsx",
      "src/desktop/installed-apps/model/setup-sheet.ts",
    ],
  },
  {
    name: "app-setup-sheet-lends-to-every-chat",
    page: "/__lightbox/?state=apps-setup-sheet--lends-to-every-chat",
    ready: "[data-setup-sheet]",
    size: { width: 1280, height: 860 },
    sources: [
      "src/desktop/installed-apps/ui/ask-cards.",
      "src/desktop/installed-apps/ui/setup-sheet.tsx",
      "src/desktop/installed-apps/ui/setup-sheet.css",
      "src/desktop/installed-apps/ui/setup-sheet.states.tsx",
      "src/desktop/installed-apps/model/setup-sheet.ts",
    ],
  },
  {
    name: "app-and-agent-icons",
    page: "/__lightbox/?state=shared-folder-file-and-agent-icons--agent-tiles",
    ready: ".app-face",
    size: { width: 1280, height: 700 },
    sources: ["src/desktop/ui/drawn-icons.states.tsx", "src/desktop/ui/app-face/"],
  },
  {
    name: "app-setup-sheet-blocked",
    page: "/__lightbox/?state=apps-setup-sheet--blocked",
    ready: "[data-setup-sheet]",
    size: { width: 1280, height: 860 },
    sources: [
      "src/desktop/installed-apps/ui/ask-cards.",
      "src/desktop/installed-apps/ui/setup-sheet.tsx",
      "src/desktop/installed-apps/ui/setup-sheet.css",
      "src/desktop/installed-apps/ui/setup-sheet.states.tsx",
      "src/desktop/installed-apps/model/setup-sheet.ts",
    ],
  },
  {
    name: "agent-card-login-expired",
    page: "/__lightbox/?state=agents-setup-and-recovery-cards--login-expired",
    ready: ".agent-mark-card-mark",
    size: { width: 1280, height: 800 },
    sources: [
      "src/provider-authentication/ui/agent-mark-card.tsx",
      "src/provider-authentication/ui/agent-mark-card.css",
      "src/provider-authentication/ui/agent-mark-card.states.tsx",
    ],
  },
  {
    name: "agent-card-opening-refused",
    page: "/__lightbox/?state=agents-setup-and-recovery-cards--opening-refused",
    ready: ".agent-mark-card-mark",
    size: { width: 1280, height: 800 },
    sources: [
      "src/provider-authentication/ui/agent-mark-card.tsx",
      "src/provider-authentication/ui/agent-mark-card.css",
      "src/provider-authentication/ui/agent-mark-card.states.tsx",
    ],
  },
  {
    name: "agent-card-not-signed-in-narrow",
    page: "/__lightbox/?state=agents-setup-and-recovery-cards--not-signed-in",
    ready: ".agent-mark-card-mark",
    size: { width: 1280, height: 800 },
    open: async (page) => {
      await page.keyboard.press("1")
    },
    check: async (page) =>
      narrowCardFindings(await readCardParts(page.locator(".agent-mark-card").first())),
    sources: [
      "src/provider-authentication/ui/agent-mark-card.tsx",
      "src/provider-authentication/ui/agent-mark-card.css",
      "src/provider-authentication/ui/agent-mark-card.states.tsx",
    ],
  },
  {
    name: "setup-agent-picker",
    page: "/setup-preview.html",
    ready: ".nessa-setup-window",
    size: { width: 1280, height: 860 },
    open: async (page) => {
      await page.getByRole("button", { name: "Get started" }).click()
      await page.getByRole("heading", { name: "Choose an agent" }).waitFor()
      await page.getByRole("button", { name: "Codex, not installed" }).waitFor()
      await page.getByRole("button", { name: "Antigravity", exact: true }).click()
    },
    sources: [
      "setup-preview.html",
      "src/onboarding/fixture/preview.tsx",
      "src/onboarding/ui/agent-mark.tsx",
      "src/onboarding/ui/onboarding.tsx",
      "src/onboarding/ui/setup-chrome.tsx",
      "src/onboarding/ui/setup.css",
      "src/onboarding/ui/setup-gate.tsx",
    ],
  },
  {
    name: "setup-cannot-start",
    page: "/setup-preview.html",
    ready: ".nessa-setup-window",
    size: { width: 860, height: 600 },
    open: async (page) => {
      await page.addInitScript(gatewayHost, {
        endpoint: "ws://127.0.0.1:9",
        credential: "unused",
        setup: true,
        startup: { revision: 1, state: "failed", message: "" },
      })
      await page.goto(new URL("/index.html?surface=setup", page.url()).href)
      await page.getByRole("button", { name: "Get started" }).click()
      await page.getByRole("heading", { name: "Nessa can’t start" }).waitFor()
      await page.waitForTimeout(600)
    },
    sources: [
      "src/composition/setup-window.tsx",
      "src/onboarding/ui/onboarding.tsx",
      "src/onboarding/ui/setup.css",
    ],
  },
]
