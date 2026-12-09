import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import {
  holdTurn,
  lastMessage,
  leader,
  processOf,
  standingBy,
  stopped,
} from "../pair-leader.ts"

const HOLD_MS = 15_000

export default story(
  {
    rule: "LEAD-002",
    scenario: "paused-leader-late-writes-dropped",
    needs: ["world.pair", "fault.kill", "records.read"],
    world: { gateway: gateway.pair(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, agents, abort }) => {
    const zombie = await leader(world, abort)
    const client = await people.owner.client({ replica: zombie.slot })
    await agents.codex.queueTurn(holdTurn(HOLD_MS))
    const { conversationId } = await client.conversation.create({ agent: "codex" })
    await client.conversation.submit(
      client.conversation.prepare(conversationId, "outlive the pause"),
    )
    await waitFor(
      () => lastMessage(client, conversationId),
      (message) => message?.status === "running",
      abort,
      "the turn to run on the leader",
    )
    world.faults.pause(processOf(zombie))
    const next = await leader(world, abort, zombie)
    const successor = await people.owner.client({ replica: next.slot })
    const settled = await waitFor(
      async () => (await successor.conversation.read(conversationId)).messages,
      (messages) =>
        messages.at(-1)?.status === "completed" && messages.at(-1)?.retried === true,
      abort,
      "the next leader to carry the paused leader's turn to its end",
    )
    const shape = (messages: typeof settled) =>
      messages.map((each) => [each.executionId, each.status])
    world.faults.resume(processOf(zombie))
    await stopped(world, abort, zombie.slot)
    assert.deepEqual(
      shape((await successor.conversation.read(conversationId)).messages),
      shape(settled),
      "the woken old leader wrote nothing into the records",
    )
    await successor.conversation.submit(
      successor.conversation.prepare(conversationId, "still served"),
    )
    const served = await waitFor(
      () => lastMessage(successor, conversationId),
      (message) => message?.userText === "still served" && message.status === "completed",
      abort,
      "the next leader to keep serving after the old one woke",
    )
    assert.equal(served?.retried ?? false, false)
    await world.faults.restart(processOf(zombie))
    await standingBy(world, abort, zombie.slot)
  },
)
