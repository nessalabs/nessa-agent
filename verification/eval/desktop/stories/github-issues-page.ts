import assert from "node:assert/strict"
import type { Page } from "playwright"
import { FIRST_PAGE_MS, startPreviewServer } from "../../enterprise/preview-server.ts"
import { gateway, story } from "../../src/index.ts"

const PAGE = "/github-issues-preview.html"
const DIAGRAM = ".gh-md svg[aria-roledescription]"
const TITLEBAR_ROW = 48
const STEP_MS = 20_000

async function readDiagram(page: Page) {
  return page.locator(DIAGRAM).evaluate((drawing) => {
    const text = drawing.closest(".gh-md")
    const box = drawing.querySelector(".node rect, .node polygon")
    const label = drawing.querySelector(".nodeLabel, .node text")
    if (!text || !box || !label) throw new Error("the diagram has no labelled box")
    return {
      width: drawing.getBoundingClientRect().width,
      room: text.getBoundingClientRect().width,
      box: getComputedStyle(box).fill,
      label: getComputedStyle(label).color,
    }
  })
}

export default story(
  {
    rule: "GHPAGE-001",
    scenario: "a-diagram-in-an-opened-issue",
    needs: ["world.local", "world.window.chromium"],
    world: { gateway: gateway.local() },
  },
  async ({ people, abort }) => {
    const preview = await startPreviewServer(abort)
    try {
      const window = await people.owner.window("chromium")
      try {
        const browser = window.page.context().browser()
        assert.ok(browser, "browser handle available")
        const boxes: string[] = []
        for (const colorScheme of ["light", "dark"] as const) {
          const context = await browser.newContext({
            viewport: { width: 1200, height: 900 },
            colorScheme,
          })
          try {
            const page = await context.newPage()
            page.setDefaultTimeout(STEP_MS)
            await page.goto(new URL(PAGE, preview.url).href, { timeout: FIRST_PAGE_MS })
            await page.getByText("Open the rest on GitHub").waitFor()
            await page.getByText("Fix the hero image on small screens").click()
            await page.locator(DIAGRAM).waitFor()

            const drawn = await readDiagram(page)
            assert.ok(drawn.width <= drawn.room, `${drawn.width} in ${drawn.room}`)
            assert.notEqual(drawn.box, drawn.label, `${colorScheme}: label on its box`)
            assert.notEqual(drawn.box, "rgb(0, 0, 0)", `${colorScheme}: box fill`)
            boxes.push(drawn.box)

            await page
              .getByRole("button", { name: /expand/i })
              .first()
              .click()
            const opened = page.locator("dialog[open]")
            await opened.waitFor()
            const panel = await opened.boundingBox()
            assert.ok(panel && panel.y > TITLEBAR_ROW, `panel at ${panel?.y}`)

            await page.keyboard.press("Escape")
            await opened.waitFor({ state: "detached" })
            const issue = page.locator('[role="dialog"][aria-modal="true"]')
            assert.ok(await issue.isVisible(), "the issue stays open")
            process.stderr.write(
              `github-issues-page ${colorScheme}: diagram ${Math.round(drawn.width)}px in ${Math.round(drawn.room)}px, box ${drawn.box}, label ${drawn.label}, opened at y=${panel.y}\n`,
            )
          } finally {
            await context.close()
          }
        }
        assert.notEqual(boxes[0], boxes[1], "each scheme has its own colors")
      } finally {
        await window.close()
      }
    } finally {
      await preview.close()
    }
  },
)
