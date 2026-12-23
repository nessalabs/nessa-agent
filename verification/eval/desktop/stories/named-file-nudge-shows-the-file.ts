import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { openChat, chat } from "../../turns/pages/chat.ts"
import { waitForTurn } from "../../turns/turns.ts"
import { auditRecords, TURN_ORIGIN_AUDIT, type AuditRecord } from "../records/audit.ts"
import { send, decisionFor, queueNext, roomToQueue } from "../nudge.ts"
import { end, publish, say, writeFile } from "../steps/artifacts.ts"
import { newChat } from "../../src/client-steps.ts"

export default story(
  {
    rule: "NUDGE-001",
    scenario: "named-file-shown-after-nudge",
    needs: ["world.local", "agent.mock", "world.window.chromium", "records.read"],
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
        writeFile("report.md", "# Q4\n\nRevenue grew.\n"),
        roomToQueue,
        say("I wrote the report to `report.md`."),
        end,
      ],
    })
    const prompt = "write the q4 report"
    const seen = await send(client, conversationId, prompt)
    await queueNext(
      codex,
      { steps: [publish("report.md"), say("Shown: report.md"), end] },
      abort,
    )
    const { turn } = await waitForTurn(
      client,
      conversationId,
      seen,
      prompt,
      abort,
      "the turn that names report.md to complete",
    )
    assert.equal(turn.status, "completed")

    const decision = await decisionFor(
      world.records,
      conversationId,
      turn.executionId,
      abort,
    )
    assert.equal(decision.decision, "queued")
    assert.deepEqual(decision.names, ["report.md"])
    assert.deepEqual(decision.found, ["named"])

    const nudgeId = `nudge-${turn.executionId}`
    const view = await waitFor(
      () => client.calls.sessions.get({ conversationId }),
      (read) =>
        read.messages.some(
          (each) => each.executionId === nudgeId && each.status === "completed",
        ) && (read.artifacts ?? []).some((each) => each.name === "report.md"),
      abort,
      "the nudge turn to complete and report.md to be published",
    )
    assert.equal(
      view.messages.filter((each) => each.executionId.startsWith("nudge-")).length,
      1,
      "one nudge for the one chain",
    )

    const origin = (await world.records.read<AuditRecord>(TURN_ORIGIN_AUDIT))
      .map((row) => row.value)
      .find(
        (value) => (value.target as { executionId?: unknown }).executionId === nudgeId,
      )
    assert.ok(origin, "the nudge turn has a turn-origin record")
    assert.deepEqual(origin.origin, {
      kind: "nudge",
      from: { conversationId, executionId: turn.executionId },
      cause: "named_file",
    })

    const window = await people.owner.window("chromium")
    await openChat(window.page, conversationId)
    const line = window.page.locator(`${chat.focusedPane} [data-role="nudge"]`)
    await waitFor(
      () => line.count(),
      (count) => count === 1,
      abort,
      "the quiet nudge line to show",
    )
    assert.equal((await line.innerText()).trim(), "Asked to show report.md")
    await waitFor(
      () => window.page.locator('[data-published-file="report.md"]').count(),
      (count) => count === 1,
      abort,
      "the report.md card to show",
    )
    const pane = await window.page.locator(chat.focusedPane).innerText()
    assert.equal(
      pane.includes("[Unshown files]"),
      false,
      "the ask's own text stays hidden",
    )
    assert.deepEqual(window.errors(), [])
  },
)
