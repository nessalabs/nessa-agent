import assert from "node:assert/strict"
import type { CheckContext, WindowEngine } from "../src/api.ts"
import { FIRST_PAGE_MS, startPreviewServer } from "../enterprise/preview-server.ts"

const WEBHOOKS_PREVIEW = "/settings-preview.html?view=webhooks-empty"
const ROW = "[data-webhook-row]"
const STEP_MS = 15_000

export async function githubAppIsOneRow(
  engine: WindowEngine,
  { people, abort }: Pick<CheckContext, "people" | "abort">,
) {
  const preview = await startPreviewServer(abort)
  try {
    const window = await people.owner.window(engine)
    try {
      const browser = window.page.context().browser()
      assert.ok(browser, "browser handle available")
      const context = await browser.newContext({ viewport: { width: 1440, height: 900 } })
      try {
        const page = await context.newPage()
        page.setDefaultTimeout(STEP_MS)
        const errors: string[] = []
        page.on("pageerror", (error) => errors.push(error.message))
        await page.goto(new URL(WEBHOOKS_PREVIEW, preview.url).href, {
          timeout: FIRST_PAGE_MS,
        })
        const opened = () =>
          page.evaluate(() => document.documentElement.dataset.openedInBrowser)
        const connect = page.locator('[data-webhooks="connect-github"]')
        await connect.focus()
        await page.keyboard.press("Enter")

        const row = page.locator(ROW)
        await row.waitFor()
        await connect.waitFor({ state: "detached" })
        assert.equal(await row.count(), 1, "one row for the App")
        const hookId = await row.getAttribute("data-webhook-row")
        const menu = page.locator(`[data-webhooks="more-${hookId}"]`)
        const focused = await menu.evaluate((each) => each === document.activeElement)
        assert.ok(focused, "the keyboard is on the new row's menu")
        const connectedAt = await opened()
        assert.match(connectedAt ?? "", /^https:/)

        await page.evaluate(() => delete document.documentElement.dataset.openedInBrowser)
        await page.keyboard.press("Enter")
        await page.locator(`[data-webhooks="configure-${hookId}"]`).click()
        assert.equal(await opened(), connectedAt, "the row's own address")
        assert.deepEqual(errors, [], "no uncaught page errors")
        process.stderr.write(
          `webhooks-github-app ${engine}: 1 row, 0 connect rows, focus on its menu, same address twice, 0 errors\n`,
        )
      } finally {
        await context.close()
      }
    } finally {
      await window.close()
    }
  } finally {
    await preview.close()
  }
}
