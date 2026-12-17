import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import type { Page } from "playwright"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { makeChannel } from "../stores.ts"

interface Clearance {
  readonly paneWidth: number
  readonly gridTop: number | null
  readonly buttonsBottom: number | null
}

async function clearance(page: Page): Promise<Clearance> {
  return page.locator(".project-page .workspace-terminal-pane").evaluate((pane) => {
    const grid = pane.querySelector('[data-slot="terminal"]')?.getBoundingClientRect()
    const buttons = Array.from(
      pane.querySelectorAll(".workspace-pane-actions button"),
    ).map((button) => button.getBoundingClientRect())
    return {
      paneWidth: pane.getBoundingClientRect().width,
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
    needs: ["world.local", "world.window.chromium", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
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
    assert.equal(
      await page
        .locator(
          '.project-tabs [role="tab"][aria-selected="true"][data-tab^="terminal:"]',
        )
        .count(),
      1,
      "the terminal opened as the project's front tab",
    )

    const viewport = page.viewportSize()
    assert.ok(viewport, "page has a viewport size")
    try {
      let before: number = (await clearance(page)).paneWidth
      for (const width of [viewport.width, 760]) {
        const resized = width !== viewport.width
        await page.setViewportSize({ width, height: viewport.height })
        const measured: Clearance = await waitFor(
          () => clearance(page),
          (each) =>
            each.gridTop !== null &&
            each.buttonsBottom !== null &&
            (!resized || each.paneWidth < before),
          abort,
          `terminal grid and header buttons to lay out at ${width}px`,
        )
        assert.ok(
          measured.gridTop !== null &&
            measured.buttonsBottom !== null &&
            measured.gridTop - measured.buttonsBottom >= 8,
          `at ${width}px the terminal's first row starts at least a gutter (8 px) below the header's buttons ` +
            `(grid top ${measured.gridTop}, buttons bottom ${measured.buttonsBottom})`,
        )
        before = measured.paneWidth
      }
    } finally {
      await page.setViewportSize(viewport)
    }
  },
)
