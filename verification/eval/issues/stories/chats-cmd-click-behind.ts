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
  frontTab,
  openProject,
  openProjectTab,
  tabIds,
  waitForFront,
} from "../window/projects.ts"
import { everyProject, newChat } from "../../src/client-steps.ts"

export default story(
  {
    rule: "PROJ-007",
    scenario: "cmd-click-opens-behind-chats",
    needs: WITH_WINDOW,
    world: agentWorld(),
  },
  async ({ people, abort }) => {
    const projectId = await asApp(people, async (client) => {
      const id = await secondProject(client)
      for (const word of ["Beta", "Alpha"]) {
        const chatId = randomUUID()
        await newChat(client, {
          conversationId: chatId,
          agent: LEAD_AGENT,
          channelId: id,
        })
        await sendAndSettle(client, chatId, `Behind chat ${word}`, new Set(), abort)
      }
      return id
    })
    const name = await asApp(people, async (client) => {
      const listed = await everyProject(client)
      return listed.channels.find((each) => each.channelId === projectId)?.name ?? ""
    })
    const window = await ownerWindow(people)
    const page = window.page
    await openProject(page, name)
    await openProjectTab(page, "Chats")
    assert.equal(await waitForFront(page, "chats", abort), "chats")

    const project = page.locator(`${PROJECT_PAGE}[data-project="${projectId}"]`)
    const rows = project.locator(".project-chats-row")
    await rows.nth(1).waitFor({ timeout: 15_000 })
    const behindId = await rows.first().getAttribute("data-chat")
    assert.ok(behindId, "chat row has no data-chat")

    await rows.first().click({ modifiers: ["ControlOrMeta"] })
    await page.waitForFunction(
      (expected) => {
        const ids = Array.from(
          document.querySelectorAll('.project-tabs [role="tab"]'),
        ).map((each) => each.getAttribute("data-tab"))
        return ids[ids.indexOf("chats") + 1] === expected
      },
      `chat:${behindId}`,
      { timeout: 10_000 },
    )
    const ids = await tabIds(page)
    assert.equal(ids[ids.indexOf("chats") + 1], `chat:${behindId}`)
    assert.equal(await frontTab(page), "chats", "cmd-click must leave Chats in front")
    assert.deepEqual(window.errors(), [])
  },
)
