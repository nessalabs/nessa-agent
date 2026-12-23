import assert from "node:assert/strict"
import { gateway, mock, story } from "../../src/index.ts"
import { exhaustFailedTurnRetries, waitForTurn } from "../../turns/turns.ts"
import { auditRecords } from "../records/audit.ts"
import {
  send,
  decisionFor,
  nudgeDecisions,
  nudgeTurns,
  queueNext,
  roomToQueue,
} from "../nudge.ts"
import { end, say, writeFile } from "../steps/artifacts.ts"
import { newChat } from "../../src/client-steps.ts"

export default story(
  {
    rule: "NUDGE-004",
    scenario: "failed-turn-not-asked",
    needs: ["world.local", "agent.mock", "records.read"],
    world: {
      gateway: gateway.local(),
      agents: { codex: mock.codex() },
      records: [auditRecords],
    },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const codex = world.agent("codex")
    const { conversationId } = await newChat(client, { agent: "codex" })

    const failTurn = {
      steps: [
        writeFile("report.md", "# Q4\n"),
        say("Wrote `report.md`."),
        { do: "fail", message: "Provider connection lost" },
      ],
    }
    await codex.queueTurn(failTurn)
    const prompt = "write the report then fail"
    const seen = await send(client, conversationId, prompt)
    const tries = await exhaustFailedTurnRetries(
      client,
      (turn) => codex.queueTurn(turn),
      conversationId,
      seen,
      prompt,
      failTurn,
      abort,
    )
    assert.equal(tries.at(-1)?.status, "failed")

    await codex.queueTurn({ steps: [roomToQueue, say("It is in report.md."), end] })
    const after = "where is the report"
    const seenAfter = await send(client, conversationId, after)
    await queueNext(codex, { steps: [say("Shown."), end] }, abort)
    const { turn } = await waitForTurn(
      client,
      conversationId,
      seenAfter,
      after,
      abort,
      after,
    )
    const decision = await decisionFor(
      world.records,
      conversationId,
      turn.executionId,
      abort,
    )
    assert.equal(decision.decision, "queued")
    assert.equal((await nudgeDecisions(world.records, conversationId)).length, 1)
    for (const failed of tries)
      assert.equal(
        (await nudgeTurns(client, conversationId)).some(
          (each) => each.executionId === `nudge-${failed.executionId}`,
        ),
        false,
      )
  },
)
