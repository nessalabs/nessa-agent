import assert from "node:assert/strict"
import { waitFor, type CheckContext } from "../src/index.ts"
import { openLibraryPlace } from "./pages/library-tabs.ts"
import { sampleIssuesWindow, type Engine } from "./sample-window.ts"
import { commandKey } from "../src/command-key.ts"

const ROW_MS = 15_000

export async function libraryDrawsOneAdd(engine: Engine, context: CheckContext) {
  const page = await sampleIssuesWindow(engine, context)
  const add = page.locator(".issues-add:visible")
  const home = page.locator(".library-home:not([hidden])")
  const own = home.locator("[data-library-add]")
  await openLibraryPlace(page)
  await own.waitFor()
  assert.equal(await add.count(), 0, "Add on the Library page")
  assert.equal((await own.innerText()).trim(), "New")
  for (const width of [1440, 760, 480, 400]) {
    await page.setViewportSize({ width, height: 800 })
    await waitFor(
      () =>
        home.evaluate((element) => {
          const drawn = (selector: string) =>
            element.querySelector(selector)?.getClientRects()[0]
          const head = drawn(".library-head")
          const box = drawn("[data-library-add]")
          const title = drawn(".library-title")
          if (!head || !box || !title) return undefined
          return {
            fromRowEnd: Math.abs(box.right - head.right),
            fromTitle: box.left - title.right,
            fromTitleMiddle: Math.abs(
              box.top + box.height / 2 - title.top - title.height / 2,
            ),
          }
        }),
      (row) =>
        row !== undefined &&
        row.fromRowEnd <= 1 &&
        row.fromTitle >= 0 &&
        row.fromTitleMiddle <= 1,
      AbortSignal.any([context.abort, AbortSignal.timeout(ROW_MS)]),
      `New to end the row, clear of the title and level with it, ${width} wide`,
    )
  }
  await page.setViewportSize({ width: 1440, height: 800 })

  await home.locator("[data-library-card] .library-card-open").first().click()
  await page.locator(".artifact-tab:visible").waitFor()
  await add.waitFor()
  assert.equal(await add.count(), 1, "one Add beside an artifact")

  await page.locator('.project-tabs [role="tab"]').first().click()
  await own.waitFor()
  await add.waitFor({ state: "hidden" })

  await page.keyboard.press(`${await commandKey(page)}+t`)
  await page.locator(".library-new-tab:visible").waitFor()
  await add.waitFor()
}
