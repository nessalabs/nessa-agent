import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import {
  handedOver,
  holdTurn,
  lastMessage,
  leader,
  sentPrompt,
  standingBy,
} from "../pair-leader.ts"
import { newChat, sendText } from "../../src/client-steps.ts"

const HOLD_MS = 15_000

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
    await agents.codex.queueTurn(holdTurn(HOLD_MS))
    const { sessionId: conversationId } = await newChat(client, { agent: "codex" })
    await sendText(client, conversationId, "carry this turn on")
    await waitFor(
      () => lastMessage(client, conversationId),
      (message) => message?.status === "running",
      abort,
      "the turn to run on the leader",
    )
    await handedOver(agents.codex, abort, "carry this turn on")
    await world.faults.kill(first.process, "SIGKILL")
    const next = await leader(world, abort, first)
    assert.ok(next.epoch > first.epoch, "the lease moved to a higher epoch")
    const successor = await people.owner.client({ replica: next.slot })
    const carried = await waitFor(
      () => lastMessage(successor, conversationId),
      (message) => message?.status === "completed",
      abort,
      "the next leader to carry the cut-off turn to its end",
    )
    assert.equal(carried?.retried, true, "the carried turn is marked retried")
    assert.equal(carried?.userText, "carry this turn on")
    const prompts = (await agents.codex.frames()).flatMap((frame) =>
      sentPrompt(frame.frame),
    )
    assert.match(
      prompts.at(-1) ?? "",
      /^\[Nessa restarted while you were working on this request[^\n]*\]\n\nThe request was:\n\ncarry this turn on$/,
      `the next leader's agent was asked the running turn again, told it was cut off mid-work; it was asked ${JSON.stringify(prompts)}`,
    )
    await world.faults.restart(first.process)
    await standingBy(world, abort, first.slot)
  },
)
