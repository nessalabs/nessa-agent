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
  waitForFront,
} from "../window/projects.ts"
import { everyProject, newChat } from "../../src/client-steps.ts"

export default story(
  {
    rule: "PROJ-007",
    scenario: "click-peeks-at-a-live-chat",
    needs: WITH_WINDOW,
    world: agentWorld(),
  },
  async ({ people, abort }) => {
    const projectId = await asApp(people, async (client) => {
      const id = await secondProject(client)
      for (const word of ["Beta", "Alpha"]) {
        const chatId = randomUUID()
        await newChat(client, {
          sessionId: chatId,
          agent: LEAD_AGENT,
          projectId: id,
        })
        await sendAndSettle(client, chatId, `Peek chat ${word}`, new Set(), abort)
      }
      return id
    })
    const name = await asApp(people, async (client) => {
      const listed = await everyProject(client)
      return listed.channels.find((each) => each.projectId === projectId)?.name ?? ""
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
    await earlier.first().click()

    const peek = project.locator(".project-peek")
    await peek.waitFor({ timeout: 10_000 })
    assert.equal(await frontTab(page), "chats", "peeking must keep Chats in front")
    await page
      .locator(".project-peek-chat .desktop-composer [data-composer-field]")
      .first()
      .waitFor({ timeout: 10_000 })

    const first = await peek.getAttribute("data-peek")
    await peek.focus()
    await page.keyboard.press("j")
    await page.waitForFunction(
      (previous) => {
        const current = document.querySelector(".project-peek")?.getAttribute("data-peek")
        return current !== null && current !== previous
      },
      first,
      { timeout: 10_000 },
    )

    await page.keyboard.press("Escape")
    await peek.waitFor({ state: "detached", timeout: 10_000 })
    assert.equal(await frontTab(page), "chats")
    assert.deepEqual(window.errors(), [])
  },
)
