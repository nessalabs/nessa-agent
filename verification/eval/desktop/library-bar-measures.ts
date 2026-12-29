import assert from "node:assert/strict"
import type { Page } from "playwright"
import { waitFor, type CheckContext } from "../src/index.ts"
import { openLibraryPlace } from "./pages/library-tabs.ts"
import { chooseFilter } from "./pages/library.ts"
import { sampleIssuesWindow, type Engine } from "./sample-window.ts"

const WIDTHS = [1440, 1000, 820, 760, 660, 600, 480, 400]

const measure = (page: Page) =>
  page.evaluate(() => {
    const at = (selector: string) => {
      const found = document.querySelector(`.library-home:not([hidden]) ${selector}`)
      if (!found) throw new Error(`no ${selector} in the Library`)
      return found.getBoundingClientRect()
    }
    const bar = at(".library-bar")
    const names = at(".library-places")
    const last = at('.library-places [role="tab"]:last-child')
    const filter = at(".library-filter")
    const layout = at(".library-layout")
    return {
      search: at(".library-search").right,
      bar: [bar.left, bar.right] as const,
      names: names.right,
      last: last.right,
      filter: [filter.left, filter.right, filter.top] as const,
      layout: [layout.left, layout.right] as const,
      below: filter.top >= names.bottom,
    }
  })

export async function libraryBarKeepsRight(engine: Engine, context: CheckContext) {
  const page = await sampleIssuesWindow(engine, context)
  await openLibraryPlace(page)
  for (const chosen of [false, true]) {
    if (chosen) {
      await page.setViewportSize({ width: 1440, height: 800 })
      await chooseFilter(page, "type", "Documents")
      await chooseFilter(page, "from", "Made for me")
      await chooseFilter(page, "where", "Published")
    }
    for (const width of WIDTHS) {
      await page.setViewportSize({ width, height: 800 })
      const what = `${width} wide, ${chosen ? "three filters" : "no filter"}`
      const now = await waitFor(
        () => measure(page),
        (each) => Math.abs(each.layout[1] - each.search) <= 1,
        context.abort,
        `${what}: grid and list to end where the search field ends`,
      )
      assert.ok(now.last <= now.names + 1, `${what}: a tab's name is cut`)
      assert.ok(now.filter[1] <= now.layout[0], `${what}: Filter runs under the switch`)
      assert.ok(now.filter[0] >= now.bar[0] - 1, `${what}: Filter leaves the page`)
      assert.ok(
        now.below || now.filter[0] >= now.names,
        `${what}: Filter is drawn over the tabs`,
      )
      if (width >= 660 && !chosen) assert.ok(!now.below, `${what}: Filter wrapped`)
    }
  }
}
