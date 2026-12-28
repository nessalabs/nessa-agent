import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import type { Page } from "playwright"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { makeChannel } from "../stores.ts"
import { motionSettled } from "../pages/motion.ts"

const PICTURE = Buffer.from(
  "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk+A8AAQUBAScY42YAAAAASUVORK5CYII=",
  "base64",
)
const HEADER = ".workspace-pane-home .desktop-header"
const CUSTOMIZE = `${HEADER} .desktop-header-customize`
const SIDEBAR_TOGGLE = '[aria-controls="workspace-sidebar"]'

async function measure(page: Page) {
  return page.locator(CUSTOMIZE).evaluate((button) => {
    const at = (selector: string) => {
      const found = document.querySelector(selector)
      if (!found) throw new Error(`${selector} is not on the page`)
      const { left, top, right, bottom } = found.getBoundingClientRect()
      return { left, top, right, bottom }
    }
    const { left, top, right, bottom } = button.getBoundingClientRect()
    const front = document.elementFromPoint((left + right) / 2, (top + bottom) / 2)
    return {
      button: { left, top, right, bottom },
      header: at(".workspace-pane-home .desktop-header"),
      add: at(".workspace-titlebar-extra .issues-add"),
      greeting: at(".workspace-pane-home .desktop-greeting"),
      takesPointer: button.contains(front),
    }
  })
}

async function customizeIsClear(page: Page, where: string, abort: AbortSignal) {
  await motionSettled(page, abort, `${where}: the home to settle`)
  const { button, header, add, greeting, takesPointer } = await measure(page)
  assert.ok(
    button.top >= add.bottom,
    `${where}: Customize starts below Add (top ${button.top}, Add's bottom ${add.bottom})`,
  )
  assert.ok(
    button.bottom <= greeting.top,
    `${where}: Customize ends above the greeting (${button.bottom}, ${greeting.top})`,
  )
  assert.ok(
    Math.abs(header.right - button.right - 24) <= 1 &&
      Math.abs(header.bottom - button.bottom - 42) <= 1,
    `${where}: Customize sits at the art's bottom right ` +
      `(${header.right - button.right} from the right, ${header.bottom - button.bottom} from the header's foot)`,
  )
  assert.ok(takesPointer, `${where}: nothing lies over Customize`)

  await page.locator(CUSTOMIZE).click()
  const menu = page.getByRole("menu")
  await menu.waitFor()
  await motionSettled(page, abort, `${where}: the menu to settle`)
  const box = await menu.boundingBox()
  const viewport = page.viewportSize()
  assert.ok(box && viewport)
  assert.ok(
    box.x >= 0 &&
      box.y >= 0 &&
      box.x + box.width <= viewport.width &&
      box.y + box.height <= viewport.height,
    `${where}: the menu opens inside the window (${JSON.stringify(box)})`,
  )
  await page.keyboard.press("Escape")
  await menu.waitFor({ state: "detached" })
}

async function headerIsPlain(page: Page, when: string) {
  const drawn = await page.locator(HEADER).evaluate((header) => ({
    words: header.textContent?.trim(),
    pictures: header.querySelectorAll("img, pre, canvas, video").length,
  }))
  assert.deepEqual(
    drawn,
    { words: "Customize", pictures: 0 },
    `${when}: the header holds only its Customize button`,
  )
}

async function everyWidthAndSidebar(page: Page, art: string, abort: AbortSignal) {
  for (const sidebar of ["open", "closed"]) {
    for (const size of [
      { width: 1440, height: 900 },
      { width: 800, height: 480 },
      { width: 640, height: 560 },
    ]) {
      await page.setViewportSize(size)
      await customizeIsClear(
        page,
        `${art}, sidebar ${sidebar}, ${size.width}x${size.height}`,
        abort,
      )
    }
    await page.setViewportSize({ width: 1440, height: 900 })
    await page.locator(SIDEBAR_TOGGLE).first().click()
    const closed = sidebar === "open"
    await page
      .locator(`.workspace-window[data-sidebar="${closed ? "closed" : "open"}"]`)
      .waitFor()
  }
}

export default story(
  {
    rule: "RESP-002",
    scenario: "customize-sits-bottom-right-clear-of-add",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ people, abort }) => {
    const owner = await people.owner.app()
    const named = randomUUID()
    await makeChannel(owner, named)

    const { page } = await people.owner.window("chromium", { host: "desktop" })
    await page.setViewportSize({ width: 1440, height: 900 })
    await page.evaluate(() =>
      window.localStorage.setItem("nessa.desktop.workspace-layout", "issues"),
    )
    await page.reload()
    await page
      .locator(".issues-side")
      .getByText(`Channel ${named.slice(0, 8)}`, { exact: true })
      .first()
      .click()
    await page.locator(".project-page").waitFor()
    if ((await page.locator(CUSTOMIZE).count()) === 0) {
      await page.keyboard.press("ControlOrMeta+KeyT")
      await page.getByRole("button", { name: "New chat", exact: true }).last().click()
    }
    await waitFor(
      () => page.locator(CUSTOMIZE).count(),
      (count) => count === 1,
      abort,
      "the project's new chat to show its header",
    )

    await headerIsPlain(page, "before a picture is chosen")
    await everyWidthAndSidebar(page, "plain", abort)

    await page.locator(CUSTOMIZE).click()
    const [chooser] = await Promise.all([
      page.waitForEvent("filechooser"),
      page.getByRole("menuitem", { name: "Choose image or GIF…" }).click(),
    ])
    await chooser.setFiles({
      name: "picture.png",
      mimeType: "image/png",
      buffer: PICTURE,
    })
    await page.getByRole("button", { name: "Done", exact: true }).click()
    await page.locator(`${HEADER} .desktop-header-image`).waitFor()

    await everyWidthAndSidebar(page, "picture", abort)

    await page.locator(CUSTOMIZE).click()
    await page.getByRole("menuitem", { name: "Remove picture" }).click()
    await page.locator(`${HEADER} .desktop-header-image`).waitFor({ state: "detached" })
    await headerIsPlain(page, "once the picture is removed")
  },
)
