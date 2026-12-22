import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import type { Page } from "playwright"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { makeChannel } from "../stores.ts"

interface Clearance {
  readonly paneWidth: number
  readonly rowTop: number | null
  readonly rowBottom: number | null
  readonly tabsBottom: number | null
  readonly buttonTops: readonly number[]
}

async function clearance(page: Page): Promise<Clearance> {
  return page.locator(".project-page .workspace-terminal-pane").evaluate((pane) => {
    const row = pane.querySelector('[data-slot="terminal-row"]')?.getBoundingClientRect()
    return {
      paneWidth: pane.getBoundingClientRect().width,
      rowTop: row?.top ?? null,
      rowBottom: row?.bottom ?? null,
      tabsBottom:
        document
          .querySelector('.project-tabs [role="tab"][aria-selected="true"]')
          ?.getBoundingClientRect().bottom ?? null,
      buttonTops: Array.from(pane.querySelectorAll(".workspace-pane-actions button"))
        .map((button) => button.getBoundingClientRect())
        .filter((box) => box.width > 0 && box.height > 0)
        .map((box) => box.top),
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
            each.rowTop !== null &&
            each.tabsBottom !== null &&
            each.buttonTops.length > 0 &&
            (!resized || each.paneWidth < before),
          abort,
          `terminal first row, tab strip and details button to lay out at ${width}px`,
        )
        const { rowTop, rowBottom, tabsBottom, buttonTops } = measured
        assert.ok(rowTop !== null && rowBottom !== null && tabsBottom !== null)
        assert.ok(
          rowTop - tabsBottom >= 8,
          `at ${width}px the terminal's first row starts at least a gutter (8 px) below the tab strip ` +
            `(row top ${rowTop}, tabs bottom ${tabsBottom})`,
        )
        assert.ok(
          buttonTops.every((top) => top >= rowBottom),
          `at ${width}px no header button lies over the terminal's first row ` +
            `(row bottom ${rowBottom}, button tops ${buttonTops.join(", ")})`,
        )
        before = measured.paneWidth
      }
    } finally {
      await page.setViewportSize(viewport)
    }
  },
)
