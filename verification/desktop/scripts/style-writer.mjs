#!/usr/bin/env node
import { attempt, CannotRun } from "./lib/cli.mjs"
import { openPage, withEngines } from "./lib/browser.mjs"
import { main } from "./lib/run.mjs"

const page = "verification/desktop/fixtures/style-writer/index.html"
const long = Array.from({ length: 40 }, (_, i) => `Line ${i + 1} of the style.`).join(
  "\n",
)

await main(
  {
    name: "style-writer",
    summary:
      "the How agents talk writer types like the composer, and a long style scrolls",
    defaults: { engine: "chromium,webkit" },
    help: `
Usage: node verification/desktop/scripts/style-writer.mjs [options]

Checks, per engine, at 1100×720 (fixtures/style-writer/):
  type    the writer's field draws at --desktop-text-read with a 1.55 line
          height and 12px × 14px padding, and its text is no smaller than
          the dialog's description
  long    40 lines keep the field at most 40% of the window high, scrolling
          inside it, with the dialog's Save still inside the window`,
  },
  async ({ rep, url, mode, options }) => {
    if (mode === "prod") throw new CannotRun("style-writer needs its dev fixture")
    await withEngines(options, rep, async (engine, browser) => {
      await attempt(rep, { engine, name: "style-writer", size: "1100x720" }, async () => {
        const handle = await openPage(browser, {
          url: new URL(page, url).href,
          width: 1100,
          height: 720,
          readySelector: '[data-reply-style-view="coordinator"]',
        })
        try {
          const p = handle.page
          const failures = []
          await p.locator('[data-reply-style-view="coordinator"]').click()
          const writer = p.locator('[data-reply-style-writer="coordinator"]')
          const field = writer.locator('[data-reply-style-text="coordinator"]')
          await field.waitFor()
          const type = await field.evaluate((el) => {
            const s = getComputedStyle(el)
            const read = getComputedStyle(el)
              .getPropertyValue("--desktop-text-read")
              .trim()
            const description = el
              .closest("[data-reply-style-writer]")
              ?.querySelector('[data-slot="dialog-description"], p')
            return {
              fontSize: parseFloat(s.fontSize),
              read: parseFloat(read),
              lineHeight: parseFloat(s.lineHeight),
              padding: [s.paddingTop, s.paddingRight, s.paddingBottom, s.paddingLeft].map(
                parseFloat,
              ),
              description: description
                ? parseFloat(getComputedStyle(description).fontSize)
                : 0,
            }
          })
          if (type.fontSize !== type.read)
            failures.push(
              `field text is ${type.fontSize}px, not --desktop-text-read ${type.read}px`,
            )
          if (Math.abs(type.lineHeight / type.fontSize - 1.55) > 0.01)
            failures.push(
              `line height is ${type.lineHeight}px for ${type.fontSize}px text`,
            )
          if (type.padding.join() !== "12,14,12,14")
            failures.push(`padding is ${type.padding.join(" ")}`)
          if (type.description > type.fontSize)
            failures.push(
              `field text ${type.fontSize}px is smaller than the description ${type.description}px`,
            )

          await field.fill(long)
          await p.waitForTimeout(200)
          const sizes = await field.evaluate((el) => ({
            height: el.getBoundingClientRect().height,
            scroll: el.scrollHeight,
            client: el.clientHeight,
            limit: window.innerHeight * 0.4,
          }))
          if (sizes.height > sizes.limit + 0.5)
            failures.push(
              `40 lines grow the field to ${sizes.height}px, past ${sizes.limit}px`,
            )
          if (sizes.scroll <= sizes.client)
            failures.push("40 lines do not scroll inside the field")
          const save = await writer
            .locator('[data-reply-style-save="coordinator"]')
            .evaluate((el) => el.getBoundingClientRect().bottom)
          if (save > 720) failures.push(`Save sits at ${save}px, below the window`)
          return { type, sizes, failures }
        } finally {
          await handle.close()
        }
      })
    })
  },
)
