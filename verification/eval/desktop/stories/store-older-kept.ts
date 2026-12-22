import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { gateway, mock, story } from "../../src/index.ts"
import { replyText, seedConversation, waitForTurn } from "../../turns/turns.ts"
import {
  CURRENT_METADATA,
  FIRST_CARRIED_METADATA,
  channelOf,
  channelRows,
  channelsFile,
  makeChannel,
  rewriteAsFirstCarried,
  schemaVersion,
} from "../stores.ts"

export default story(
  {
    rule: "GWSTART-002",
    scenario: "older-store-kept",
    needs: ["world.local", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const directory = world.server.directory
    const queue = async (turn: unknown) => {
      await world.agent("codex").queueTurn(turn)
    }
    const before = await people.owner.client()
    const channel = randomUUID()
    const channelId = await makeChannel(before, channel)
    const { conversationId, firstTurn } = await seedConversation(
      before,
      queue,
      "codex",
      "before the update",
      abort,
      undefined,
      channelId,
    )
    await world.faults.kill("gateway", "SIGTERM")
    const path = rewriteAsFirstCarried(directory)
    assert.equal(schemaVersion(path), FIRST_CARRIED_METADATA)
    await world.server.restart()
    assert.equal(
      schemaVersion(path),
      CURRENT_METADATA,
      "the older file is carried to this build's version",
    )
    const owner = await people.owner.client()
    assert.deepEqual(
      (await owner.conversation.list({})).conversations.map(
        (each) => each.conversationId,
      ),
      [conversationId],
      "the chat is still listed",
    )
    const kept = await owner.conversation.read(conversationId)
    const turn = kept.messages.find((each) => each.executionId === firstTurn.executionId)
    assert.ok(turn, "the chat keeps its history")
    assert.equal(turn.userText, "before the update")
    assert.equal(replyText(turn), replyText(firstTurn))
    assert.equal(
      channelRows(channelsFile(directory), channel),
      1,
      "a channel made before the update is kept",
    )
    assert.equal(
      channelOf(channelsFile(directory), conversationId),
      channelId,
      "the chat is still in its channel",
    )
    await queue({ steps: [{ do: "text", chunks: ["Carried on."] }, { do: "end" }] })
    await owner.conversation.submit(
      owner.conversation.prepare(conversationId, "after the update"),
    )
    const next = await waitForTurn(
      owner,
      conversationId,
      new Set([firstTurn.executionId]),
      "after the update",
      abort,
      "the kept chat to take a new turn",
    )
    assert.equal(next.turn.status, "completed")
    assert.equal(replyText(next.turn), "Carried on.")
  },
)
