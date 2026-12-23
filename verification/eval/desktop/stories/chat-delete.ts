import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { refusal, settled } from "../conversations.ts"
import { chooseOnRow, rowCount } from "../pages/rows.ts"
import { newChat, sendText } from "../../src/client-steps.ts"

export default story(
  {
    rule: "CHATROW-001",
    scenario: "delete-asked-once",
    needs: ["world.local", "agent.mock", "world.window.chromium"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ people, abort }) => {
    const owner = await people.owner.app()
    const kept = (await newChat(owner, { agent: "codex" })).conversationId
    const gone = (await newChat(owner, { agent: "codex" })).conversationId
    for (const id of [kept, gone]) {
      await sendText(owner, id, `first in ${id}`)
      assert.equal(await settled(owner, id, `first in ${id}`, abort), "completed")
    }
    const window = await people.owner.window("chromium")
    await waitFor(
      () => rowCount(window.page, gone),
      (count) => count > 0,
      abort,
      "the chat's row",
    )
    await chooseOnRow(window.page, gone, "Delete…", abort)
    const asked = window.page.locator("[data-delete-session]")
    await asked.waitFor({ timeout: 15_000 })
    assert.equal(
      await refusal(owner.calls.sessions.get({ conversationId: gone })),
      "allowed",
      "nothing is deleted before the person confirms",
    )
    await asked.locator('[data-delete-action="confirm"]').click({ timeout: 15_000 })
    await waitFor(
      () => refusal(owner.calls.sessions.get({ conversationId: gone })),
      (code) => code === "conversation_deleted",
      abort,
      "the gateway to refuse the deleted chat",
    )
    const listed = (await owner.calls.sessions.list()).conversations.map(
      (row) => row.conversationId,
    )
    assert.ok(!listed.includes(gone), "the gateway's list drops the deleted chat")
    assert.ok(listed.includes(kept), "the other chat stays listed")
    await waitFor(
      () => rowCount(window.page, gone),
      (count) => count === 0,
      abort,
      "the window to drop the deleted chat's row",
    )
    assert.ok((await rowCount(window.page, kept)) > 0, "the other chat's row stays")
    assert.deepEqual(window.errors(), [])
  },
)
