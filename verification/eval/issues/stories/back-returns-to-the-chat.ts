import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { story, waitFor } from "../../src/index.ts"
import { commandKey } from "../../src/command-key.ts"
import { everyProject, newChat } from "../../src/client-steps.ts"
import { sendAndExpectReply } from "../../desktop/pages/workspace.ts"
import { openLibraryPlace } from "../../desktop/pages/library-tabs.ts"
import { asApp } from "../client.ts"
import { secondProject } from "../projects.ts"
import { sendAndSettle } from "../turns.ts"
import { LEAD_AGENT, agentWorld } from "../world.ts"
import { WITH_WINDOW, ownerWindow } from "../window/issues-view.ts"
import { openProject, openProjectTab, waitForFront } from "../window/projects.ts"

const SAID = "Trail chat one"
const UNSENT = "words I had not sent"

export default story(
  {
    rule: "WINDOWTRAIL-004",
    scenario: "back-returns-to-the-chat",
    needs: WITH_WINDOW,
    world: agentWorld(),
  },
  async ({ world, people, abort }) => {
    const chat = randomUUID()
    const name = await asApp(people, async (client) => {
      const id = await secondProject(client)
      await newChat(client, { sessionId: chat, agent: LEAD_AGENT, projectId: id })
      await sendAndSettle(client, chat, SAID, new Set(), abort)
      const listed = await everyProject(client)
      return listed.channels.find((each) => each.projectId === id)?.name ?? ""
    })
    const window = await ownerWindow(people)
    const page = window.page
    const back = page.getByRole("button", { name: /^Go back/ })
    const forward = page.getByRole("button", { name: /^Go forward/ })
    const command = await commandKey(page)

    await openProject(page, name)
    await openProjectTab(page, "Chats")
    await waitForFront(page, "chats", abort)
    await page.locator(`.project-chats-row[data-chat="${chat}"]`).click()
    await page
      .locator(`.project-peek[data-peek="${chat}"]`)
      .getByRole("button", { name: "Open as a tab", exact: true })
      .click()
    await waitForFront(page, `chat:${chat}`, abort)
    const composer = page.getByRole("textbox", { name: "Message" }).first()
    await composer.fill(UNSENT)
    assert.equal(await forward.isDisabled(), true, "nothing is ahead yet")

    await openLibraryPlace(page)
    await page.locator(".issues-side").getByText("Tasks", { exact: true }).first().click()
    await page.locator(".issues-view[data-scope='all']").waitFor()

    await back.click()
    await page.locator(".library-home:not([hidden]) [data-library-page]").waitFor()
    await page.keyboard.press(`${command}+BracketLeft`)
    await waitForFront(page, `chat:${chat}`, abort)
    await page.locator(".workspace-chat", { hasText: SAID }).first().waitFor()
    await waitFor(
      () => composer.innerText(),
      (text) => text.trim() === UNSENT,
      abort,
      "the unsent words to be in the composer again",
    )
    await sendAndExpectReply(
      page,
      world.agent(LEAD_AGENT),
      "and carry on",
      "carrying on where we were",
      abort,
    )

    await page.keyboard.press(`${command}+BracketRight`)
    await page.locator(".library-home:not([hidden]) [data-library-page]").waitFor()
    await asApp(people, (client) => client.sessions.delete({ sessionId: chat }))
    await waitFor(
      () => page.locator(`[data-tab="chat:${chat}"]`).count(),
      (count) => count === 0,
      abort,
      "the deleted chat's tab to close",
    )
    await back.click()
    await waitForFront(page, "chats", abort)
    assert.deepEqual(window.errors(), [])
  },
)
