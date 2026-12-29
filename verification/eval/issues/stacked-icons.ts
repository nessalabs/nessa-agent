import assert from "node:assert/strict"
import type { CheckContext } from "../src/index.ts"
import {
  openSampleHistory,
  sampleIssuesWindow,
  type Engine,
} from "../desktop/sample-window.ts"
import { commandKey } from "../src/command-key.ts"

const PAGES = ["Tasks", "Chats", "Artifacts"]
const ROW = ".issues-side .issues-side-row[data-space]"

export async function stackedIconsAreSolid(engine: Engine, context: CheckContext) {
  const page = await sampleIssuesWindow(engine, context)
  await openSampleHistory(page)
  const row = page.locator(ROW, { hasText: "History" }).first()
  await row.locator(".project-tab-stack-face").nth(1).waitFor()
  for (const theme of ["dark", "light"]) {
    const faces = await row
      .locator(".project-tab-stack-face")
      .evaluateAll((all, dark) => {
        document.documentElement.classList.toggle("dark", dark)
        const pen = document.createElement("canvas").getContext("2d", {
          willReadFrequently: true,
        })
        if (!pen) throw new Error("no canvas")
        return all.map((face) => {
          const tile = face.querySelector(":scope > .app-face") ?? face
          pen.clearRect(0, 0, 1, 1)
          pen.fillStyle = getComputedStyle(tile).backgroundColor
          pen.fillRect(0, 0, 1, 1)
          const box = tile.getBoundingClientRect()
          const slot = face.getBoundingClientRect()
          return {
            solid: pen.getImageData(0, 0, 1, 1).data[3],
            covers: box.width >= slot.width - 0.5 && box.height >= slot.height - 0.5,
          }
        })
      }, theme === "dark")
    assert.deepEqual(
      faces,
      faces.map(() => ({ solid: 255, covers: true })),
      `${theme}: an icon in the stack lets the one behind it through`,
    )
  }
  const tab = (name: string) =>
    page.locator('.project-tabs [role="tab"]:visible', { hasText: name })
  assert.equal(await tab("History").locator(".project-tab-icon .app-face").count(), 1)

  await page.locator(".issues-side").getByText("desktop-app", { exact: true }).click()
  for (const name of PAGES) {
    await page.keyboard.press(`${await commandKey(page)}+t`)
    const tile = page
      .locator(".project-new-tab-open:visible")
      .getByRole("button", { name: new RegExp(`^${name}`) })
    await page.locator(".project-new-tab-open:visible").waitFor()
    await tile.first().click()
    await tab(name).first().waitFor()
    assert.equal(
      await tab(name).first().locator(".project-tab-icon .app-face").count(),
      1,
      `${name} has no tile`,
    )
  }
}
