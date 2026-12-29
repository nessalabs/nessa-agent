import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { story, waitFor } from "../../src/index.ts"
import { newChat, sendText } from "../../src/client-steps.ts"
import { closeSettings } from "../../src/window-settings.ts"
import { AGENT, appWorld, FULL, install } from "../apps.ts"
import { settled } from "../conversations.ts"
import { openAppPage, uninstallApp } from "../pages/apps.ts"

const APP = "planner"
const TITLE = "Planner"
const OWN = "Garden"

export default story(
  {
    rule: "SPACE-007",
    scenario: "an-uninstalled-app-takes-its-project",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: appWorld(),
  },
  async ({ people, abort }) => {
    const owner = await people.owner.app()
    const model = (await owner.agents.list()).items.find((each) => each.agent === AGENT)
      ?.models[0]?.modelId
    assert.ok(model, "the agent has a model")
    await owner.projects.create(
      { name: OWN, agent: AGENT, model, coordinator: false },
      { requestId: randomUUID() },
    )
    await install(owner, APP, FULL)
    await owner.plugins.setPinned(
      { pluginId: APP, sidebar: true },
      { requestId: randomUUID() },
    )
    const project = (await owner.plugins.list()).items.find(
      (each) => each.pluginId === APP,
    )?.setup?.projectId
    assert.ok(project, "setup made the app's own project")
    const name = (await owner.projects.list()).items.find(
      (each) => each.projectId === project,
    )?.name
    assert.ok(name, "the app's own project has a name")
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
    const projects = page.locator(".projects-page")
    await side.getByText(TITLE, { exact: true }).first().waitFor()

    await openAppPage(page, abort, APP)
    await uninstallApp(page, abort, APP)
    await closeSettings(page, abort)

    await side.getByText("Projects", { exact: true }).first().click()
    await projects.getByText(OWN, { exact: true }).first().waitFor()
    await waitFor(
      async () => [
        await projects.getByText(name, { exact: true }).count(),
        await side.getByText(name, { exact: true }).count(),
        await side.getByText(TITLE, { exact: true }).count(),
      ],
      (left) => left.every((count) => count === 0),
      abort,
      "the uninstalled app's project to leave Projects and the sidebar",
    )
    assert.deepEqual(opened.errors(), [])
  },
)
