import assert from "node:assert/strict"
import { waitFor, type CheckContext } from "../src/index.ts"
import { openSampleHistory, sampleIssuesWindow, type Engine } from "./sample-window.ts"

export async function clearRowsAreEven(engine: Engine, context: CheckContext) {
  const page = await sampleIssuesWindow(engine, context)
  await openSampleHistory(page)
  await page.getByRole("button", { name: "Clear browsing data…" }).click()
  const dialog = page.getByRole("dialog", { name: "Clear browsing data" })
  const rows = dialog.locator('[data-slot="checkbox-list-row"]')
  await rows.first().waitFor()
  const count = await rows.count()
  assert.equal(count, 2)
  for (let at = 0; at < count; at += 1) {
    const row = rows.nth(at)
    await row.hover()
    const seen = await waitFor(
      () =>
        row.evaluate((node) => {
          const style = getComputedStyle(node)
          const box = node.getBoundingClientRect()
          const mark = node.querySelector("input")?.getBoundingClientRect()
          const title = node
            .closest('[role="dialog"]')
            ?.querySelector("h2")
            ?.getBoundingClientRect()
          return {
            tint: style.backgroundColor,
            corners: [
              style.borderTopLeftRadius,
              style.borderTopRightRadius,
              style.borderBottomRightRadius,
              style.borderBottomLeftRadius,
            ].map(parseFloat),
            before: (mark?.left ?? 0) - box.left,
            after: parseFloat(style.paddingRight),
            off: (mark?.left ?? 0) - (title?.left ?? 0),
          }
        }),
      (each) => !["rgba(0, 0, 0, 0)", "transparent"].includes(each.tint),
      context.abort,
      `row ${at} to be tinted under the pointer`,
    )
    assert.ok((seen.corners[0] ?? 0) > 0, `row ${at} has square corners`)
    assert.equal(new Set(seen.corners).size, 1, `row ${at}: ${seen.corners.join(", ")}`)
    assert.equal(seen.before, seen.after, `row ${at}: uneven sides`)
    assert.ok(seen.before >= 8, `row ${at}: ${seen.before} before its checkbox`)
    assert.ok(Math.abs(seen.off) <= 1, `row ${at}: ${seen.off} from the title's edge`)
  }
}
