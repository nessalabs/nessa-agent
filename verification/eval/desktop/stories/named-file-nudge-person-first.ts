import assert from "node:assert/strict"
import { gateway, mock, story } from "../../src/index.ts"
import { waitForTurn } from "../../turns/turns.ts"
import { auditRecords } from "../records/audit.ts"
import { send, decisionFor, nudgeTurns, queueNext } from "../nudge.ts"
import { end, say, writeFile } from "../steps/artifacts.ts"
import { newChat } from "../../src/client-steps.ts"

export default story(
  {
    rule: "NUDGE-003",
    scenario: "person-spoke-first",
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

    await codex.queueTurn({
      steps: [
        writeFile("report.md", "# Q4\n"),
        { do: "pause", ms: 6_000 },
        say("Wrote `report.md`."),
        end,
      ],
    })
    const prompt = "write the report slowly"
    const seen = await send(client, conversationId, prompt)
    await queueNext(codex, { steps: [say("Noted."), end] }, abort)
    const follow = "and add a summary"
    await send(client, conversationId, follow)
    const { turn } = await waitForTurn(
      client,
      conversationId,
      seen,
      prompt,
      abort,
      prompt,
    )
    assert.equal(turn.status, "completed")

    const decision = await decisionFor(
      world.records,
      conversationId,
      turn.executionId,
      abort,
    )
    assert.equal(decision.decision, "person_spoke")
    assert.match(String(decision.because), /^person input /)
    const next = await waitForTurn(client, conversationId, seen, follow, abort, follow)
    assert.equal(next.turn.status, "completed")
    assert.deepEqual(await nudgeTurns(client, conversationId), [])
  },
)
