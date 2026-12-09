import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { lastMessage, leader, processOf, standingBy } from "../pair-leader.ts"

export default story(
  {
    rule: "LEAD-001",
    scenario: "killed-leader-turn-carried-on",
    needs: ["world.pair", "fault.kill", "records.read"],
    world: { gateway: gateway.pair(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, agents, abort }) => {
    const first = await leader(world, abort)
    const client = await people.owner.client({ replica: first.slot })
    await agents.codex.queueTurn({
      steps: [
        { do: "text", chunks: ["working"] },
        { do: "pause", ms: 600_000 },
        { do: "end" },
      ],
    })
    const { conversationId } = await client.conversation.create({ agent: "codex" })
    await client.conversation.submit(
      client.conversation.prepare(conversationId, "carry this turn on"),
    )
    await waitFor(
      () => lastMessage(client, conversationId),
      (message) => message?.status === "running",
      abort,
      "the turn to run on the leader",
    )
    await world.faults.kill(processOf(first), "SIGKILL")
    const next = await leader(world, abort, first)
    assert.ok(
      (next.epoch ?? 0) > (first.epoch ?? 0),
      "the next leader leads at a higher epoch",
    )
    await world.faults.restart(processOf(first))
    await standingBy(world, abort, first.slot)
    const successor = await people.owner.client({ replica: next.slot })
    const carried = await waitFor(
      () => lastMessage(successor, conversationId),
      (message) => message?.status === "completed",
      abort,
      "the next leader to carry the cut-off turn to its end",
    )
    assert.equal(carried?.retried, true, "the carried turn is marked retried")
    assert.equal(carried?.userText, "carry this turn on")
  },
)
