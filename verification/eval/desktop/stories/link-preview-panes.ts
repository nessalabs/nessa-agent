import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { installLivePages, livePages, shownPage } from "../linked-pages.ts"
import { createChatInWindow } from "../pages/workspace.ts"

const NOTES = "https://notes.test/read"

export default story(
  {
    rule: "LINKPOP-006",
    scenario: "link-preview-three-panes",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const owner = await people.owner.app()
    const { page } = await people.owner.window("chromium", { host: "desktop" })
    await page.evaluate(() =>
      window.localStorage.setItem("nessa.desktop.workspace-layout", "columns"),
    )
    await page.reload()
    await installLivePages(page)
    await createChatInWindow(
      page,
      owner,
      world.agent("codex"),
      "Where is it written?",
      NOTES,
      abort,
    )
    await page.locator('[data-role="agent"]').getByRole("link", { name: NOTES }).click()
    const preview = page.locator("[data-link-preview]")
    const popped = await shownPage(page, NOTES, abort)
    await preview.getByRole("button", { name: "Open in panel" }).click()
    await preview.waitFor({ state: "detached" })
    const panel = page.locator(".workspace-panel")
    await panel.locator(".workspace-browser:not([hidden])").waitFor()
    const kept = await waitFor(
      () => shownPage(page, NOTES, abort),
      (each) => each.bounds !== null && each.bounds.width < (popped.bounds?.width ?? 0),
      abort,
      "the page to be drawn in the panel",
    )
    const box = await panel.boundingBox()
    assert.ok(
      box && kept.bounds && kept.bounds.left >= box.x - 1,
      "the page stands inside the chat's right panel",
    )
    assert.deepEqual(
      [kept.key, kept.shows, (await livePages(page)).length],
      [popped.key, 1, 1],
      "the panel holds the same live page, never loaded again",
    )
    assert.ok(
      await page.locator('[data-role="agent"]').getByRole("link").isVisible(),
      "the chat stays beside it",
    )
  },
)
