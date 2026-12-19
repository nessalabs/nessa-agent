import assert from "node:assert/strict"
import { story, waitFor } from "../../src/index.ts"
import { agentWorld } from "../world.ts"
import { WITH_WINDOW, chooseLayout, ownerWindow } from "../window/issues-view.ts"

const RECENTS_ROW = ".issues-side .issues-side-row[data-space]"

export default story(
  {
    rule: "PROJ-019",
    scenario: "recents-row-menu-deletes-the-chat",
    needs: WITH_WINDOW,
    world: agentWorld(),
  },
  async ({ people, abort }) => {
    const window = await ownerWindow(people)
    const page = window.page
    await chooseLayout(page, "Issues")
    await page.locator(".issues-side .issues-side-new").click({ timeout: 15_000 })
    await page.getByRole("button", { name: "New chat", exact: true }).first().click({
      timeout: 15_000,
    })
    const composer = page.locator(".desktop-composer textarea").first()
    await composer.waitFor({ timeout: 15_000 })
    await composer.fill("Recents row menu check")
    await composer.press("Enter")
    const row = page.locator(RECENTS_ROW, { hasText: "Recents row menu check" })
    await row.first().waitFor({ timeout: 30_000 })

    await row.first().click({ button: "right" })
    await page.getByRole("menuitem", { name: "Close tab" }).waitFor({ timeout: 15_000 })
    await page.getByRole("menuitem", { name: "Delete…" }).click()
    const dialog = page.getByRole("dialog")
    await dialog.getByRole("button", { name: "Delete", exact: true }).click({
      timeout: 15_000,
    })
    await waitFor(
      () => row.count(),
      (count) => count === 0,
      abort,
      "the deleted chat's row to leave Recents",
    )
    assert.deepEqual(window.errors(), [])
  },
)
