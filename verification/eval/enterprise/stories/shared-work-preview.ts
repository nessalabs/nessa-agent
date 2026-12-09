import assert from "node:assert/strict"
import type { Page } from "playwright"
import { gateway, story, waitFor } from "../../src/index.ts"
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
const STEP_MS = 10_000

async function waitVisible(
  check: () => Promise<boolean>,
  abort: AbortSignal,
  what: string,
) {
  await waitFor(
    check,
    (ok) => ok,
    AbortSignal.any([abort, AbortSignal.timeout(STEP_MS)]),
    what,
  )
}

async function checkDraft(page: Page, abort: AbortSignal) {
  await page.getByRole("button", { name: new RegExp(ISSUE) }).click()
  const editor = page.getByRole("textbox", { name: "Leave a comment" })
  await editor.fill("Unsent planting note")
  await page.getByRole("button", { name: "Disconnect gateway" }).click()
  const away = page.getByText(/is away\. This issue opens again/)
  await waitVisible(async () => (await away.count()) > 0, abort, "away banner attached")
  await waitVisible(
    async () => (await editor.count()) === 0 || !(await editor.isVisible()),
    abort,
    "comment editor hidden while gateway away",
  )
  await page.getByRole("button", { name: "Reconnect gateway" }).click()
  await waitVisible(
    async () => (await editor.count()) > 0 && (await editor.isVisible()),
    abort,
    "comment editor restored after reconnect",
  )
  const draft = await editor.inputValue()
  assert.equal(draft, "Unsent planting note")
  await page.getByRole("button", { name: "Comment", exact: true }).click()
  const posted = page.getByText(draft, { exact: true })
  await waitVisible(
    async () => (await posted.count()) > 0 && (await posted.first().isVisible()),
    abort,
    "posted comment visible",
  )
  assert.equal(await posted.count(), 1)
}

async function checkChat(page: Page, abort: AbortSignal) {
  await page.getByRole("button", { name: new RegExp(ISSUE) }).click()
  await page.getByRole("button", { name: "Raised bed layout", exact: true }).click()
  const scenario = page.locator(ACTIVE_SCENARIO)
  await waitVisible(
    async () => (await scenario.count()) > 0 && (await scenario.first().isVisible()),
    abort,
    "active shared scenario visible",
  )
  assert.equal(await scenario.first().getAttribute("data-active-session"), SESSION_ID)
}

async function checkNames(page: Page, abort: AbortSignal) {
  await page.getByRole("button", { name: new RegExp(ISSUE) }).click()
  const detail = page.getByRole("article", { name: new RegExp(ISSUE) })
  const mira = detail.getByText("Mira’s issue", { exact: true })
  const kai = detail.getByText(/opened by Kai /)
  await waitVisible(
    async () => (await mira.count()) > 0 && (await kai.count()) > 0,
    abort,
    "linked member names visible",
  )
  assert.equal(await detail.getByText(/Local Mira|Local Kai/).count(), 0)
}

async function checkFeed(page: Page, abort: AbortSignal) {
  await page.getByRole("button", { name: /Garden planner/ }).click()
  await page.locator(TASKS_TAB).click()
  await waitVisible(
    async () => (await page.locator(TASK_ROW).count()) > 0,
    abort,
    "shared project task row visible",
  )
  const subscriptions = page.locator(TASK_SUBSCRIPTIONS)
  assert.equal(await subscriptions.getAttribute("data-task-subscriptions"), "1")
  await page.getByRole("button", { name: "Update another gateway" }).click()
  await waitVisible(
    async () => (await page.locator(OTHER_GATEWAY).count()) > 0,
    abort,
    "other gateway update reflected",
  )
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
            const pageErrors: string[] = []
            page.on("pageerror", (error) => pageErrors.push(error.message))
            page.setDefaultTimeout(8_000)
            await page.goto(new URL(SHARES_SCENARIO, preview.url).href, {
              timeout: 45_000,
            })
            await waitFor(
              async () => (await page.locator(READY).count()) > 0,
              (ready) => ready,
              AbortSignal.any([abort, AbortSignal.timeout(15_000)]),
              "shares preview ready",
            )
            await runCheck(page, abort)
            assert.deepEqual(pageErrors, [], "no uncaught page errors")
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
