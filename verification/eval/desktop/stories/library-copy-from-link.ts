import assert from "node:assert/strict"
import { gateway, mock, story } from "../../src/index.ts"
import { menuItem, openSampleLibrary, waitForFocus } from "../pages/library-folders.ts"

export default story(
  {
    rule: "LIBACT-009",
    scenario: "copy-box-by-pointer-and-keyboard",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ people, abort }) => {
    const base = await people.owner.window("chromium", { host: "desktop" })
    const origin = new URL(base.page.url()).origin
    const page = await base.page.context().newPage()
    await openSampleLibrary(page, origin, "library-all")

    await page.locator(".library-title").click({ button: "right" })
    await menuItem(page, "New folder").waitFor()
    assert.deepEqual(await page.getByRole("menuitem").allInnerTexts(), [
      "Copy from a link…",
      "New folder",
    ])
    await menuItem(page, "Copy from a link…").click()
    const field = page.getByRole("textbox", { name: "Link to the app" })
    await waitForFocus(page, "Link to the app", abort, "the link field")
    await field.fill("https://sprint-board-sam.nessa.page")
    await page.keyboard.press("Enter")
    await page
      .getByRole("dialog")
      .getByText("The owner doesn’t let others copy this.")
      .waitFor()
    await page.keyboard.press("Escape")
    await field.waitFor({ state: "detached" })
    await waitForFocus(page, "New", abort, "back on the button that adds things")

    await page.keyboard.press("Enter")
    await menuItem(page, "Copy from a link…").waitFor()
    await waitForFocus(page, "Copy from a link…", abort, "the first item")
    await page.keyboard.press("Enter")
    await field.waitFor()
    await page.getByRole("button", { name: "Not now" }).click()
    await field.waitFor({ state: "detached" })

    await page.locator("[data-library-own-folder]").first().click()
    await page.locator(".library-crumb-back").waitFor()
    assert.equal(
      await page.locator("[data-library-add]").count(),
      0,
      "a copy goes to no folder, so a folder does not offer it",
    )
  },
)
