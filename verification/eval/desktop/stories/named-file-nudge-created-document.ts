import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { openChat, chat } from "../../turns/pages/chat.ts"
import { waitForTurn } from "../../turns/turns.ts"
import { auditRecords } from "../records/audit.ts"
import { send, decisionFor, queueNext, roomToQueue } from "../nudge.ts"
import { editFile, end, publish, say, writeFile } from "../steps/artifacts.ts"
import { newChat } from "../../src/client-steps.ts"

export default story(
  {
    rule: "NUDGE-005",
    scenario: "created-document-shown-after-nudge",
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
        writeFile("notes.md", "# Notes\n"),
        editFile("old.md", "# Old\n"),
        publish("old.md"),
        say("Shown: old"),
        end,
      ],
    })
    const earlier = "start the notes"
    const before = await send(client, conversationId, earlier)
    const { turn: first } = await waitForTurn(
      client,
      conversationId,
      before,
      earlier,
      abort,
      "the notes turn",
    )
    const shown = await decisionFor(
      world.records,
      conversationId,
      first.executionId,
      abort,
    )
    assert.equal(shown.decision, "already_shown")

    await codex.queueTurn({
      steps: [
        editFile("notes.md", "# Notes\n\nMore.\n"),
        editFile("old.md", "# Old, rewritten\n", null),
        editFile("brief.md", "# Sherlock Holmes\n\nA brief.\n"),
        editFile("main.rs", "fn main() {}\n"),
        roomToQueue,
        say("Done, the brief is ready."),
        end,
      ],
    })
    const prompt = "research sherlock holmes and write a brief"
    const seen = await send(client, conversationId, prompt)
    await queueNext(
      codex,
      { steps: [publish("brief.md"), say("Shown: Sherlock Holmes"), end] },
      abort,
    )
    const { turn } = await waitForTurn(
      client,
      conversationId,
      seen,
      prompt,
      abort,
      "the turn that writes brief.md without naming it to complete",
    )
    assert.equal(turn.status, "completed")

    const decision = await decisionFor(
      world.records,
      conversationId,
      turn.executionId,
      abort,
    )
    assert.equal(decision.decision, "queued")
    assert.deepEqual(decision.names, ["brief.md"])
    assert.deepEqual(decision.found, ["created"])

    const nudgeId = `nudge-${turn.executionId}`
    const view = await waitFor(
      () => client.calls.sessions.get({ conversationId }),
      (read) =>
        read.messages.some(
          (each) => each.executionId === nudgeId && each.status === "completed",
        ) && (read.artifacts ?? []).some((each) => each.name === "brief.md"),
      abort,
      "the nudge turn to complete and brief.md to be published",
    )
    const brief = (view.artifacts ?? []).find((each) => each.name === "brief.md")
    assert.equal(brief?.mimeType, "text/markdown")

    const window = await people.owner.window("chromium")
    await openChat(window.page, conversationId)
    const line = window.page.locator(`${chat.focusedPane} [data-role="nudge"]`)
    await waitFor(
      () => line.count(),
      (count) => count === 1,
      abort,
      "the quiet nudge line to show",
    )
    assert.equal((await line.innerText()).trim(), "Asked to show brief.md")
    await waitFor(
      () => window.page.locator('[data-published-file="brief.md"]').count(),
      (count) => count === 1,
      abort,
      "the brief.md card to show",
    )
    assert.deepEqual(window.errors(), [])
  },
)
