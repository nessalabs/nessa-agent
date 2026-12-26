import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { story, waitFor } from "../../src/index.ts"
import { newChat, sendText } from "../../src/client-steps.ts"
import { AGENT, appWorld, FULL, install } from "../apps.ts"
import { settled } from "../conversations.ts"

const APP = "planner"
const TITLE = "Planner"
const QUIET = "wall-clock"

export default story(
  {
    rule: "SPACE-006",
    scenario: "an-app-and-its-chats-are-one-place",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: appWorld(),
  },
  async ({ people, abort }) => {
    const owner = await people.owner.app()
    await install(owner, APP, FULL)
    await install(owner, QUIET, ["issues.read"])
    for (const pluginId of [APP, QUIET])
      await owner.plugins.setPinned(
        { pluginId, sidebar: true },
        { requestId: randomUUID() },
      )
    const listed = (await owner.plugins.list()).items
    const of = (id: string) => listed.find((each) => each.pluginId === id)
    assert.equal(of(APP)?.keepsSessions, true)
    assert.equal(of(QUIET)?.keepsSessions, undefined)
    const project = of(APP)?.setup?.projectId
    assert.ok(project, "setup made the app's own project")
    const chat = randomUUID()
    await newChat(owner, { sessionId: chat, agent: AGENT, projectId: project })
    await sendText(owner, chat, "Plan the week")
    assert.equal(await settled(owner, chat, "Plan the week", abort), "completed")

    const opened = await people.owner.window("chromium", { host: "desktop" })
    const { page } = opened
    await page.setViewportSize({ width: 1280, height: 860 })
    await page.evaluate(() =>
      window.localStorage.setItem("nessa.desktop.workspace-layout", "issues"),
    )
    await page.reload()
    const side = page.locator(".issues-side")
    const named = side.getByText(TITLE, { exact: true })
    const tabs = page.locator(".project-tabs [role=tab]")
    const home = page.locator(`[data-app-home="${APP}"]`)
    const add = page.getByRole("button", { name: "Add", exact: true })
    const tile = (name: string) =>
      page.locator(".project-new-tab-tile").filter({ hasText: name })
    const tabsAre = (count: number, what: string) =>
      waitFor(
        () => tabs.count(),
        (now) => now === count,
        abort,
        what,
      )

    await named.first().click()
    await home.waitFor()
    assert.equal(await named.count(), 1, "an app has one entry in the sidebar")
    await tabsAre(1, "the app's own page to be the only tab")
    assert.equal(
      await page.locator(".project-tabs").getByRole("button", { name: /close/i }).count(),
      0,
      "the app's page can't be closed",
    )

    await add.click()
    await home.waitFor({ state: "hidden" })
    await tile("New chat").waitFor()
    assert.equal(await tile("Tasks").count(), 0)
    await page
      .locator(".project-new-tab")
      .getByText("Plan the week", { exact: true })
      .first()
      .click()
    await page
      .locator("article[data-pane-key]")
      .getByText("Plan the week")
      .filter({ visible: true })
      .first()
      .waitFor()
    await tabsAre(2, "the chat to take the New tab's place")

    await add.click()
    await tile("New chat").click()
    const field = page.locator("article[data-pane-key] [data-composer-field]").first()
    await field.click()
    await page.keyboard.type("Move the exam")
    await page.keyboard.press("Enter")
    await waitFor(
      async () =>
        (await owner.sessions.list()).items.filter((each) => each.projectId === project)
          .length,
      (count) => count === 2,
      abort,
      "the new chat to be made in the app's own project",
    )
    await tabsAre(3, "the new chat to keep its tab in the app")

    await side.getByText("Projects", { exact: true }).first().click()
    await page.locator(".projects-page").waitFor()
    assert.equal(
      await page.locator(".projects-page").getByText(TITLE, { exact: true }).count(),
      0,
      "the app's project is not one of the projects",
    )

    await side.getByText("Wall clock", { exact: true }).first().click()
    await page.locator(`[data-app-home="${QUIET}"]`).waitFor()
    assert.equal(await tabs.count(), 0, "an app without chats is only its page")
    assert.deepEqual(opened.errors(), [])
  },
)
