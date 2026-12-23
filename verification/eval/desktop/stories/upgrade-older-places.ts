import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { gateway, mock, story } from "../../src/index.ts"
import { refusal, settled } from "../conversations.ts"
import { asOlderHere, asPlacedOnWorker } from "../places.ts"
import { newChat, sendText } from "../../src/client-steps.ts"

const transcript = (view: {
  messages: readonly { executionId?: string; userText?: string }[]
}) => view.messages.map(({ executionId, userText }) => [executionId, userText])

export default story(
  {
    rule: "PLACE-001",
    scenario: "older-places-kept",
    needs: ["world.local", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const before = await people.owner.client()
    const here = randomUUID()
    const elsewhere = randomUUID()
    for (const id of [here, elsewhere]) {
      await newChat(before, { conversationId: id, agent: "codex" })
      await sendText(before, id, `first in ${id}`)
      assert.equal(await settled(before, id, `first in ${id}`, abort), "completed")
    }
    const listed = async (client: typeof before) =>
      (await client.calls.sessions.list()).conversations
        .map((row) => row.conversationId)
        .sort()
    const ids = await listed(before)
    const history = transcript(
      await before.calls.sessions.get({ conversationId: elsewhere }),
    )
    await world.faults.kill("gateway", "SIGTERM")
    asOlderHere(world.server.directory, here)
    asPlacedOnWorker(world.server.directory, elsewhere)
    await world.server.restart()
    const owner = await people.owner.client()
    assert.deepEqual(
      await listed(owner),
      ids,
      "the upgraded gateway lists every chat it listed",
    )
    assert.deepEqual(
      transcript(await owner.calls.sessions.get({ conversationId: elsewhere })),
      history,
      "a chat an older build placed on a worker keeps its history",
    )
    assert.equal(
      await refusal(sendText(owner, elsewhere, "again")),
      "environment_not_configured",
      "a message to a chat placed on a worker is refused",
    )
    assert.deepEqual(
      transcript(await owner.calls.sessions.get({ conversationId: elsewhere })),
      history,
      "the refused send changes nothing",
    )
    await sendText(owner, here, "after the upgrade")
    assert.equal(
      await settled(owner, here, "after the upgrade", abort),
      "completed",
      "a chat placed here still runs",
    )
  },
)
