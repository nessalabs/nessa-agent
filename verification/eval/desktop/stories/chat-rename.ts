import assert from "node:assert/strict"
import type { PersonClient } from "../../src/api.ts"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { settled } from "../conversations.ts"
import { chooseOnRow, rowCount, rowTitled, sendInChat } from "../pages/rows.ts"
import { newChat, sendText } from "../../src/client-steps.ts"

const title = async (client: PersonClient, id: string) =>
  (await client.calls.sessions.list()).conversations.find(
    (row) => row.conversationId === id,
  )?.title

export default story(
  {
    rule: "CHATROW-002",
    scenario: "rename-kept",
    needs: ["world.local", "agent.mock", "world.window.chromium"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ people, abort }) => {
    const owner = await people.owner.app()
    const id = (await newChat(owner, { agent: "codex" })).conversationId
    await sendText(owner, id, "before the rename")
    assert.equal(await settled(owner, id, "before the rename", abort), "completed")
    const window = await people.owner.window("chromium")
    await waitFor(
      () => rowCount(window.page, id),
      (count) => count > 0,
      abort,
      "the chat's row",
    )
    const renamed = `Renamed ${id.slice(0, 8)}`
    await chooseOnRow(window.page, id, "Rename", abort)
    const field = window.page.locator("[data-session-rename]")
    await field.fill(renamed)
    await field.press("Enter")
    await waitFor(
      () => title(owner, id),
      (now) => now === renamed,
      abort,
      "the gateway's list to say the new title",
    )
    await waitFor(
      () => rowTitled(window.page, id, renamed),
      (count) => count > 0,
      abort,
      "the window's row to say the new title",
    )
    await sendInChat(window.page, id, "after the rename")
    assert.equal(await settled(owner, id, "after the rename", abort), "completed")
    assert.equal(
      await title(owner, id),
      renamed,
      "a message after the rename keeps the person's title",
    )
    await waitFor(
      () =>
        window.page
          .locator(".workspace-conversation")
          .getByText("after the rename", { exact: true })
          .count(),
      (shown) => shown > 0,
      abort,
      "the window to show the message sent after the rename",
    )
    assert.ok(
      (await rowTitled(window.page, id, renamed)) > 0,
      "the window's row keeps the new title after the message",
    )
    assert.equal(
      await rowTitled(window.page, id, "before the rename"),
      0,
      "the window's row does not go back to the first message's title",
    )
    assert.deepEqual(window.errors(), [])
  },
)
