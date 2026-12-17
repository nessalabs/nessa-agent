import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import type { Page } from "playwright"
import { gateway, story, waitFor } from "../../src/index.ts"
import { makeChannel } from "../stores.ts"

async function clearance(page: Page) {
  return page.locator(".workspace-terminal-pane").evaluate((pane) => {
    const grid = pane.querySelector('[data-slot="terminal"]')?.getBoundingClientRect()
    const buttons = Array.from(
      pane.querySelectorAll(".workspace-pane-actions button"),
    ).map((button) => button.getBoundingClientRect())
    return {
      gridTop: grid?.top ?? null,
      buttonsBottom: buttons.length
        ? Math.max(...buttons.map((each) => each.bottom))
        : null,
    }
  })
}

export default story(
  {
    rule: "TERM-003",
    scenario: "terminal-tab-first-row-clears-header",
    needs: ["world.local", "world.window.chromium"],
    world: { gateway: gateway.local() },
  },
  async ({ people, abort }) => {
    const owner = await people.owner.app()
    const named = randomUUID()
    await makeChannel(owner, named)
    const projectName = `Channel ${named.slice(0, 8)}`

    const { page } = await people.owner.window("chromium")
    await page.evaluate(() =>
      window.localStorage.setItem("nessa.desktop.workspace-layout", "issues"),
    )
    await page.reload()
    await page
      .locator(".issues-side")
      .getByText(projectName, { exact: true })
      .first()
      .click()
    await page.locator(".project-page").waitFor()
    await page.keyboard.press("ControlOrMeta+KeyJ")
    const rows = page.locator(
      '.project-page .workspace-terminal-pane [data-slot="terminal-row"]',
    )
    await waitFor(
      () => rows.count(),
      (count) => count > 0,
      abort,
      "ControlOrMeta+KeyJ to open a terminal tab with its grid drawn",
    )

    const viewport = page.viewportSize()
    assert.ok(viewport, "page has a viewport size")
    try {
      for (const width of [viewport.width, 760]) {
        await page.setViewportSize({ width, height: viewport.height })
        const measured = await waitFor(
          () => clearance(page),
          (each) => each.gridTop !== null && each.buttonsBottom !== null,
          abort,
          `terminal grid and header buttons to lay out at ${width}px`,
        )
        assert.ok(
          measured.gridTop !== null &&
            measured.buttonsBottom !== null &&
            measured.gridTop >= measured.buttonsBottom,
          `at ${width}px the terminal's first row starts below the header's buttons ` +
            `(grid top ${measured.gridTop}, buttons bottom ${measured.buttonsBottom})`,
        )
      }
    } finally {
      await page.setViewportSize(viewport)
    }
  },
)
