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
    scenario: "name-sort-orders-earlier",
    needs: WITH_WINDOW,
    world: agentWorld(),
  },
  async ({ people, abort }) => {
    const projectId = await asApp(people, async (client) => {
      const id = await secondProject(client)
      for (const word of ["Zebra", "Alpha"]) {
        const chatId = randomUUID()
        await newChat(client, {
          conversationId: chatId,
          agent: LEAD_AGENT,
          channelId: id,
        })
        await sendAndSettle(client, chatId, `${word} chat for sorting`, new Set(), abort)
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
    const earlier = project.locator(
      '.project-chats-group[data-group="earlier"] .project-chats-row',
    )
    await earlier.nth(1).waitFor({ timeout: 15_000 })

    await page.getByRole("button", { name: /^Sort chats/ }).click()
    await page.getByRole("menuitemradio", { name: "Name, A to Z" }).click()
    await page.waitForFunction(
      () => {
        const titles = Array.from(
          document.querySelectorAll(
            '.project-chats-group[data-group="earlier"] .project-chats-row .desktop-list-row-label',
          ),
        ).map((each) => each.textContent?.trim() ?? "")
        const want = [...titles].sort((a, b) =>
          a.localeCompare(b, undefined, { sensitivity: "base" }),
        )
        return titles.length >= 2 && titles.every((title, at) => title === want[at])
      },
      undefined,
      { timeout: 10_000 },
    )
    assert.deepEqual(window.errors(), [])
  },
)
