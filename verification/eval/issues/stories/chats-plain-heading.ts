import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { story } from "../../src/index.ts"
import { asApp } from "../client.ts"
import { secondProject } from "../projects.ts"
import { sendAndSettle } from "../turns.ts"
import { LEAD_AGENT, agentWorld } from "../world.ts"
import { WITH_WINDOW, ownerWindow } from "../window/issues-view.ts"
import {
  PROJECT_PAGE,
  openProject,
  openProjectTab,
  waitForFront,
} from "../window/projects.ts"
import { everyProject, newChat } from "../../src/client-steps.ts"

export default story(
  {
    rule: "PROJ-008",
    scenario: "chats-are-grouped-under-a-plain-heading",
    needs: WITH_WINDOW,
    world: agentWorld(),
  },
  async ({ people, abort }) => {
    const projectId = await asApp(people, async (client) => {
      const id = await secondProject(client)
      const chatId = randomUUID()
      await newChat(client, {
        conversationId: chatId,
        agent: LEAD_AGENT,
        channelId: id,
      })
      await sendAndSettle(client, chatId, "Heading check chat", new Set(), abort)
      return id
    })
    const name = await asApp(people, async (client) => {
      const listed = await everyProject(client)
      return listed.channels.find((each) => each.channelId === projectId)?.name ?? ""
    })
    const window = await ownerWindow(people)
    const page = window.page
    await openProject(page, name)
    assert.equal(
      await page.locator(".project-tabs-name").count(),
      0,
      "the tab strip must not name the project",
    )
    await openProjectTab(page, "Chats")
    assert.equal(await waitForFront(page, "chats", abort), "chats")

    const project = page.locator(`${PROJECT_PAGE}[data-project="${projectId}"]`)
    await project.locator(".project-chats-row").first().waitFor({ timeout: 15_000 })
    const heading = (await project.locator(".project-chats-title").innerText()).trim()
    assert.equal(heading, "Chats", `Chats heading reads ${JSON.stringify(heading)}`)
    assert.deepEqual(window.errors(), [])
  },
)
