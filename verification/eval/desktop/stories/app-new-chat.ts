import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { story, waitFor } from "../../src/index.ts"
import { closeSettings } from "../../src/window-settings.ts"
import { appWorld, FULL, install } from "../apps.ts"
import { settled } from "../conversations.ts"
import { openAppsSettings } from "../pages/apps.ts"

const APP = "planner"
const TITLE = "Planner"

export default story(
  {
    rule: "SPACE-008",
    scenario: "new-chat-in-an-app-just-added",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: appWorld(),
  },
  async ({ people, abort }) => {
    const owner = await people.owner.app()
    const opened = await people.owner.window("chromium", { host: "desktop" })
    const { page } = opened
    await page.setViewportSize({ width: 1280, height: 860 })
    await page.evaluate(() =>
      window.localStorage.setItem("nessa.desktop.workspace-layout", "issues"),
    )
    await page.reload()
    const side = page.locator(".issues-side")
    await side.getByText("Projects", { exact: true }).first().waitFor()

    await install(owner, APP, FULL)
    await owner.plugins.setPinned(
      { pluginId: APP, sidebar: true },
      { requestId: randomUUID() },
    )
    const project = (await owner.plugins.list()).items.find(
      (each) => each.pluginId === APP,
    )?.setup?.projectId
    assert.ok(project, "setup made the app's own project")
    await openAppsSettings(page, abort)
    await closeSettings(page, abort)

    const row = side.getByText(TITLE, { exact: true }).first()
    await row.click()
    await page.locator(`[data-app-home="${APP}"]`).waitFor()
    await page.getByRole("button", { name: "Add", exact: true }).click()
    await page.locator(".project-new-tab-tile").filter({ hasText: "Chats" }).click()
    const chats = page.locator(".project-chats")
    await chats.getByText("No chats yet", { exact: true }).waitFor()
    await chats.getByRole("button", { name: "New chat", exact: true }).click()

    const field = page.locator("article[data-pane-key] [data-composer-field]").first()
    await field.click()
    const place = page.locator(".project-page")
    assert.match((await place.getAttribute("data-project")) ?? "", /^~app\//)
    await page.keyboard.type("hey")
    await page.keyboard.press("Enter")
    const mine = await waitFor(
      async () =>
        (await owner.sessions.list()).items.filter((each) => each.projectId === project),
      (found) => found.length === 1,
      abort,
      "the chat to be made in the app's own project",
    )
    assert.equal(await settled(owner, mine[0].sessionId, "hey", abort), "completed")

    await page.locator(".project-tabs [role=tab]").filter({ hasText: "Chats" }).click()
    await chats.locator(`[data-chat$="${mine[0].sessionId}"]`).waitFor()
    assert.equal(await chats.getByText("No chats yet", { exact: true }).count(), 0)
    assert.match((await place.getAttribute("data-project")) ?? "", /^~app\//)
    assert.deepEqual(opened.errors(), [])
  },
)
