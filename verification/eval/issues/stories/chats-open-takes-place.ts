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
  checkChatTabGeometry,
  openProject,
  openProjectTab,
  tabIds,
  waitForFront,
} from "../window/projects.ts"
import { everyProject, newChat } from "../../src/client-steps.ts"

export default story(
  {
    rule: "PROJ-007",
    scenario: "open-takes-the-chats-tab-place",
    needs: WITH_WINDOW,
    world: agentWorld(),
  },
  async ({ people, abort }) => {
    const chats = new Map<string, string>()
    const projectId = await asApp(people, async (client) => {
      const id = await secondProject(client)
      for (const word of ["Beta", "Alpha"]) {
        const chatId = randomUUID()
        const said = `Expand chat ${word}`
        await newChat(client, {
          conversationId: chatId,
          agent: LEAD_AGENT,
          channelId: id,
        })
        await sendAndSettle(client, chatId, said, new Set(), abort)
        chats.set(chatId, said)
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

    const projectSelector = `${PROJECT_PAGE}[data-project="${projectId}"]`
    const project = page.locator(projectSelector)
    const earlier = project.locator(
      '.project-chats-group[data-group="earlier"] .project-chats-row',
    )
    await earlier.nth(1).waitFor({ timeout: 15_000 })
    const opening = await earlier.first().getAttribute("data-chat")
    assert.ok(opening, "chat row has no data-chat")
    const said = chats.get(opening)
    assert.ok(said, `unexpected chat ${opening}`)

    await earlier.first().click()
    await project
      .locator(`.project-peek[data-peek="${opening}"]`)
      .getByRole("button", { name: "Open as a tab", exact: true })
      .click({ timeout: 10_000 })

    const openedTab = `chat:${opening}`
    const geometry = await checkChatTabGeometry(page, projectSelector, openedTab, said)
    assert.deepEqual(geometry.failures, [])
    assert.equal(geometry.transcriptFound, true)

    const ids = await tabIds(page)
    assert.ok(!ids.includes("chats"), `opening a chat kept Chats: ${JSON.stringify(ids)}`)
    assert.ok(
      ids.includes(openedTab),
      `tabs missing ${openedTab}: ${JSON.stringify(ids)}`,
    )
    assert.deepEqual(window.errors(), [])
  },
)
