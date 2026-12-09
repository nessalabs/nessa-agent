import assert from "node:assert/strict"
import type { Page } from "playwright"
import { gateway, story } from "../../src/index.ts"
import { startPreviewServer } from "../preview-server.ts"

const ISSUE = "Frost dates come out a week early"
const SESSION_ID = "gw:guest%003Akey-mira-mac.1:chat-beds"
const SHARES_SCENARIO = "/shares-preview.html?scenario=shared-work"
const READY =
  "[data-shared-with-you] .shared-row, [data-shared-project] .project-chats-row"
const ACTIVE_SCENARIO = "[data-shared-work-scenario]"
const OTHER_GATEWAY = '[data-shared-work-scenario][data-other-gateway="true"]'
const TASK_SUBSCRIPTIONS = "[data-task-subscriptions]"
const TASKS_TAB = '[data-shared-project] [data-tab="tasks"]'
const TASK_ROW = '[data-shared-project] [id^="issue-row-"]'

async function checkDraft(page: Page) {
  await page.getByRole("button", { name: new RegExp(ISSUE) }).click()
  const editor = page.getByRole("textbox", { name: "Leave a comment" })
  await editor.fill("Unsent planting note")
  await page.getByRole("button", { name: "Disconnect gateway" }).click()
  await page.getByText(/is away\. This issue opens again/).waitFor({ state: "attached" })
  await editor.waitFor({ state: "hidden" })
  await page.getByRole("button", { name: "Reconnect gateway" }).click()
  const draft = await editor.inputValue()
  assert.equal(draft, "Unsent planting note")
  await page.getByRole("button", { name: "Comment", exact: true }).click()
  const posted = page.getByText(draft, { exact: true })
  await posted.waitFor()
  assert.equal(await posted.count(), 1)
}

async function checkChat(page: Page) {
  await page.getByRole("button", { name: new RegExp(ISSUE) }).click()
  await page.getByRole("button", { name: "Raised bed layout", exact: true }).click()
  const scenario = page.locator(ACTIVE_SCENARIO)
  await scenario.waitFor()
  assert.equal(await scenario.getAttribute("data-active-session"), SESSION_ID)
}

async function checkNames(page: Page) {
  await page.getByRole("button", { name: new RegExp(ISSUE) }).click()
  const detail = page.getByRole("article", { name: new RegExp(ISSUE) })
  await detail.getByText("Mira’s issue", { exact: true }).waitFor()
  await detail.getByText(/opened by Kai /).waitFor()
  assert.equal(await detail.getByText(/Local Mira|Local Kai/).count(), 0)
}

async function checkFeed(page: Page) {
  await page.getByRole("button", { name: /Garden planner/ }).click()
  await page.locator(TASKS_TAB).click()
  await page.locator(TASK_ROW).first().waitFor()
  const subscriptions = page.locator(TASK_SUBSCRIPTIONS)
  assert.equal(await subscriptions.getAttribute("data-task-subscriptions"), "1")
  await page.getByRole("button", { name: "Update another gateway" }).click()
  await page.locator(OTHER_GATEWAY).waitFor()
  await page.evaluate(
    () =>
      new Promise<void>((done) =>
        requestAnimationFrame(() => requestAnimationFrame(() => done())),
      ),
  )
  assert.equal(await subscriptions.getAttribute("data-task-subscriptions"), "1")
}

export default story(
  {
    rule: "SHARE-009",
    scenario: "shared-work-draft-chat-names-and-feed",
    needs: ["world.local", "world.window.chromium"],
    world: { gateway: gateway.local() },
  },
  async ({ people, abort }) => {
    const preview = await startPreviewServer(abort)
    try {
      const baseWindow = await people.owner.window()
      try {
        const browser = baseWindow.page.context().browser()
        assert.ok(browser, "browser handle available")
        for (const runCheck of [checkDraft, checkChat, checkNames, checkFeed]) {
          const context = await browser.newContext({
            viewport: { width: 1200, height: 900 },
          })
          try {
            const page = await context.newPage()
            page.setDefaultTimeout(8_000)
            await page.goto(new URL(SHARES_SCENARIO, preview.url).href)
            await page.locator(READY).first().waitFor({ timeout: 15_000 })
            await runCheck(page)
          } finally {
            await context.close()
          }
        }
      } finally {
        await baseWindow.close()
      }
    } finally {
      await preview.close()
    }
  },
)
