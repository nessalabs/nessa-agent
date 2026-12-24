import assert from "node:assert/strict"
import { gateway, mock, story } from "../../src/index.ts"
import { waitForTurn } from "../../turns/turns.ts"
import { auditRecords } from "../records/audit.ts"
import { send, decisionFor, nudgeTurns, queueNext, roomToQueue } from "../nudge.ts"
import { end, publishAs, say, writeFile } from "../steps/artifacts.ts"
import { newChat } from "../../src/client-steps.ts"

export default story(
  {
    rule: "NUDGE-002",
    scenario: "already-shown-file-not-asked",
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
    const { sessionId: conversationId } = await newChat(client, { agent: "codex" })
    const run = async (prompt: string, steps: readonly unknown[], then?: unknown) => {
      await codex.queueTurn({ steps: [...steps, end] })
      const seen = await send(client, conversationId, prompt)
      if (then !== undefined) await queueNext(codex, then, abort)
      const { turn } = await waitForTurn(
        client,
        conversationId,
        seen,
        prompt,
        abort,
        prompt,
      )
      assert.equal(turn.status, "completed")
      return turn.turnId
    }

    const first = await run("write and show the report", [
      writeFile("report.md", "# Q4\n"),
      publishAs("report.md", "Q4 report"),
      say("Saved `report.md`."),
    ])
    const published = await decisionFor(world.records, conversationId, first, abort)
    assert.equal(published.decision, "already_shown")

    const second = await run("what is in it", [say("See report.md, as before.")])
    const unchanged = await decisionFor(world.records, conversationId, second, abort)
    assert.equal(unchanged.decision, "already_shown")
    assert.deepEqual(unchanged.names, ["report.md"])

    const third = await run(
      "update the report",
      [
        writeFile("report.md", "# Q4\n\nRevised.\n"),
        roomToQueue,
        say("Updated report.md."),
      ],
      { steps: [publishAs("report.md", "Q4 report"), say("Shown."), end] },
    )
    const changed = await decisionFor(world.records, conversationId, third, abort)
    assert.equal(changed.decision, "queued")

    assert.deepEqual(
      (await nudgeTurns(client, conversationId)).map((each) => each.turnId),
      [`nudge-${third}`],
      "only the changed file made a nudge",
    )
  },
)
