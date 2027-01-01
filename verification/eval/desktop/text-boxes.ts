import assert from "node:assert/strict"
import type { CheckContext, WindowEngine } from "../src/api.ts"
import { fillNewProject, openNewProject } from "./pages/new-project.ts"

const WAIT_MS = 10_000

export async function textBoxesHaveNoHandle(
  engine: WindowEngine,
  { people }: Pick<CheckContext, "people">,
): Promise<void> {
  const window = await people.owner.window(engine)
  const page = window.page
  await page.setViewportSize({ width: 900, height: 600 })

  const unstyled = await page.evaluate(() => {
    const box = document.body.appendChild(document.createElement("textarea"))
    const resize = getComputedStyle(box).resize
    box.remove()
    return resize
  })
  assert.equal(unstyled, "none")

  const dialog = await openNewProject(page, WAIT_MS)
  const instructions = dialog.getByRole("textbox", { name: "Instructions" })
  const measured = () =>
    instructions.evaluate((box) => ({
      resize: getComputedStyle(box).resize,
      height: (box as HTMLElement).offsetHeight,
      scrolls: box.scrollHeight > box.clientHeight,
    }))
  const empty = await measured()
  assert.equal(empty.resize, "none")
  assert.equal(empty.scrolls, false)

  await fillNewProject(
    dialog,
    { name: "notes", notes: Array.from({ length: 80 }, () => "A line").join("\n") },
    WAIT_MS,
  )
  const long = await measured()
  assert.deepEqual(long, { resize: "none", height: empty.height, scrolls: true })

  const below = await dialog.locator(".new-project-options").evaluate((row) => {
    const bounds = row.getBoundingClientRect()
    const hit = document.elementFromPoint(bounds.x + bounds.width / 2, bounds.bottom - 2)
    return hit !== null && row.contains(hit)
  })
  assert.equal(below, true)
  assert.deepEqual(window.errors(), [])
}
