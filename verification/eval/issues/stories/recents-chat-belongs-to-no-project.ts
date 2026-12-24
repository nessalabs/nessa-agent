import assert from "node:assert/strict"
import { story, waitFor } from "../../src/index.ts"
import { asApp } from "../client.ts"
import { secondProject } from "../projects.ts"
import { agentWorld } from "../world.ts"
import { WITH_WINDOW, ownerWindow } from "../window/issues-view.ts"
import { openProject } from "../window/projects.ts"
import { everyProject } from "../../src/client-steps.ts"

const said = "Recents project check"

export default story(
  {
    rule: "SPACE-005",
    scenario: "recents-chat-belongs-to-no-project",
    needs: WITH_WINDOW,
    world: agentWorld(),
  },
  async ({ people, abort }) => {
    const name = await asApp(people, async (client) => {
      const projectId = await secondProject(client)
      const { channels } = await everyProject(client)
      return channels.find((each) => each.channelId === projectId)?.name ?? ""
    })
    const window = await ownerWindow(people)
    const page = window.page
    await openProject(page, name)
    await page.locator(".issues-side .issues-side-new").click({ timeout: 15_000 })
    await page.getByRole("combobox", { name: "Ask anything" }).fill(said, {
      timeout: 15_000,
    })
    await page
      .getByRole("option", { name: new RegExp(`${said}.*Ask in a chat`) })
      .click({ timeout: 15_000 })
    const chat = await waitFor(
      () =>
        asApp(people, async (client) =>
          (await client.calls.sessions.list()).conversations.find((each) =>
            each.title?.includes(said),
          ),
        ),
      (each) => each !== undefined,
      abort,
      "the chat asked for in Recents to be listed",
    )
    assert.ok(chat)
    assert.equal(chat.channelId, undefined)
    assert.deepEqual(window.errors(), [])
  },
)
