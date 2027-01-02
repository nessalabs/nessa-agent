import {
  seededSearch,
  css,
  selectorFor,
  longChatSpec,
  reloadedInTheme,
} from "../shared.mjs"

const openAsk = async (page) => {
  await page.getByText("release", { exact: true }).first().click()
  await page.getByText("Bump Tauri to 2.4").first().click()
  await page.locator('[data-chat-ask] [aria-disabled="false"]').first().waitFor()
  await page.mouse.move(900, 200)
  await page.waitForTimeout(600)
}

export const screens = [
  {
    name: "chat-ask-card",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1280, height: 800 },
    open: openAsk,
    sources: [
      "src/desktop/workspace/ui/panes/chat-ask.",
      "src/desktop/workspace/ui/decisions/answer-status.",
    ],
  },
  {
    name: "chat-ask-failed",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1000, height: 520 },
    open: async (page) => {
      await page.route("**/panes/chat-ask.tsx*", (route) => route.abort())
      await reloadedInTheme(page, css.workspace)
      await page.getByText("release", { exact: true }).first().click()
      await page.getByText("Bump Tauri to 2.4").first().click()
      await page.locator(".desktop-composer [data-surface-load]").waitFor()
      await page.mouse.move(700, 110)
      await page.waitForTimeout(600)
    },
    sources: [
      "src/desktop/workspace/ui/panes/use-chat-ask.tsx",
      "src/desktop/workspace/ui/panes/conversation.css",
    ],
  },
  {
    name: "chat-answer-card",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1280, height: 800 },
    open: async (page) => {
      await openAsk(page)
      await page.locator("[data-chat-ask] .ask-card-option").nth(1).click()
      await page.locator("[data-answer]").waitFor()
      await page.waitForTimeout(5000)
    },
    sources: ["src/desktop/workspace/ui/transcript/message.tsx"],
  },
  {
    name: "decisions-preview-overview-project-narrow",
    page: "/decisions-preview.html?state=overview-project-narrow",
    ready: "html[data-preview-ready]",
    size: { width: 380, height: 820 },
    open: (page) =>
      page
        .locator("[data-decisions-recent-show-anyway]")
        .evaluate((button) => button.scrollIntoView({ block: "center" })),
    sources: [
      "src/desktop/workspace/ui/decisions/decisions-overview.tsx",
      "src/desktop/workspace/ui/decisions/decisions-v2.css",
      "src/desktop/workspace/ui/decisions/show-anyway.tsx",
    ],
  },
  {
    name: "chat-ask-screening",
    page: `/desktop.html${seededSearch({ ...longChatSpec, unreadTurns: undefined })}&screening`,
    ready: css.workspace,
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await page.locator(selectorFor.sessionListRowFor("load-00000")).click()
      await page.locator("[data-owner-ask-screening]").waitFor()
      const box = await page.locator(css.transcript).boundingBox()
      if (box) await page.mouse.move(box.x + box.width / 2, box.y + 8)
      await page.waitForTimeout(600)
    },
    sources: [
      "src/desktop/seeded-window.ts",
      "src/desktop/workspace/ui/transcript/owner-ask.",
    ],
  },
  {
    name: "chat-decisions-returned",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await page.locator("[data-chat-context-button]").click()
      await page.locator('[data-chat-context-open="decisions"]').click()
      const dialog = page.locator("[data-decisions-dialog]")
      await dialog.locator('[data-filter="decided"]').click()
      await dialog.locator('[data-decision="panes-gap"] button').click()
      await dialog.locator("[data-decision-show-anyway]").waitFor()
      await page.waitForTimeout(600)
    },
    check: (page) =>
      page.locator("[data-returned]").evaluate((banner) => {
        const button = banner.querySelector("[data-decision-show-anyway]")
        const words = document.createRange()
        words.selectNodeContents(button)
        const gap =
          words.getBoundingClientRect().left -
          banner.querySelector("b").getBoundingClientRect().left
        return Math.abs(gap) <= 0.5
          ? []
          : [`Show me anyway starts ${gap} px from the banner's text edge`]
      }),
    sources: [
      "src/desktop/workspace/ui/chat-views/chat-decisions.",
      "src/desktop/workspace/ui/decisions/show-anyway.tsx",
    ],
  },
  {
    name: "decisions-mac-list-closed",
    page: "/decisions-preview.html",
    ready: "html[data-preview-ready]",
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await page.getByRole("button", { name: /^Hide the list/ }).click()
      await page.getByRole("button", { name: /^Show the list/ }).waitFor()
      await page.waitForTimeout(600)
    },
    sources: [
      "src/desktop/workspace/ui/decisions/decisions-view.",
      "src/desktop/workspace/ui/decisions/decisions-opening.tsx",
    ],
  },
]
