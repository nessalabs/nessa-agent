import assert from "node:assert/strict"
import { rmSync, writeFileSync } from "node:fs"
import { join } from "node:path"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { agentControlDir, seedConversation, waitForTurn } from "../turns.ts"

function refusalCode(error: {
  readonly code?: string
  readonly message?: string
}): string {
  return error.code ?? error.message ?? "error"
}

export default story(
  {
    rule: "FRESH-003",
    scenario: "eval-start-fresh",
    needs: ["world.local", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    assert.ok(world.gateway)
    let client = await people.owner.app()
    const codex = world.agent("codex")
    const seedText = "seed start fresh chat"
    const { conversationId } = await seedConversation(
      client,
      (turn) => codex.queueTurn(turn),
      "codex",
      seedText,
      abort,
    )

    await world.server.restart()
    client = await people.owner.app()
    const control = agentControlDir(world.gateway.namespace, "codex")
    const resumeFault = join(control, "session-resume")
    const newSessionFault = join(control, "session-new")
    writeFileSync(resumeFault, "")
    writeFileSync(newSessionFault, "")
    try {
      const firstPrompt = "message after refused resume and failed new session"
      const firstAnswer = await client.conversation
        .submit(client.conversation.prepare(conversationId, firstPrompt))
        .then(() => "accepted", refusalCode)
      assert.ok(
        firstAnswer === "accepted" || firstAnswer === "context_not_restored",
        `the first message after a refused resume answered ${firstAnswer}`,
      )
      const failed = await waitFor(
        async () => {
          const view = await client.conversation.read(conversationId).catch(() => null)
          return view?.lifecycle.failure?.code === "context_not_restored"
            ? view
            : undefined
        },
        (view) => view !== undefined,
        abort,
        "the conversation to show context_not_restored",
      )
      assert.ok(failed)
      assert.equal(failed.lifecycle.phase, "failed")
      assert.equal(failed.handoffs.length, 0)

      const refused = await client.conversation
        .submit(
          client.conversation.prepare(conversationId, "second message, still refused"),
        )
        .then(() => "accepted", refusalCode)
      assert.equal(refused, "context_not_restored")
    } finally {
      rmSync(resumeFault, { force: true })
      rmSync(newSessionFault, { force: true })
    }

    const framesBefore = (await codex.frames()).length
    const started = await client.conversation.startFresh(conversationId)
    assert.equal(started.applied, true)
    const restarted = await client.conversation.read(conversationId)
    const restarts = restarted.handoffs.filter((each) => each.kind === "restart")
    assert.equal(restarts.length, 1)
    assert.equal(restarts[0]?.to?.agent, "codex")
    assert.equal(restarts[0]?.from, undefined)

    await codex.queueTurn({
      steps: [{ do: "text", chunks: ["Answered in the fresh session."] }, { do: "end" }],
    })
    const freshPrompt = "message in the fresh session"
    const seen = new Set(restarted.messages.map((each) => each.executionId))
    await client.conversation.submit(
      client.conversation.prepare(conversationId, freshPrompt),
    )
    const { turn } = await waitForTurn(
      client,
      conversationId,
      seen,
      freshPrompt,
      abort,
      "the first turn of the fresh session to complete",
    )
    assert.equal(turn.status, "completed")

    const sent = (await codex.frames())
      .slice(framesBefore)
      .filter((each) => each.direction === "received")
      .map((each) => JSON.stringify(each.frame))
    assert.ok(
      sent.some((frame) => frame.includes('"session/new"')),
      "the fresh session opens with session/new",
    )
    assert.equal(
      sent.some((frame) => frame.includes('"session/resume"')),
      false,
      "the fresh session never asks to resume",
    )
    assert.ok(
      sent.some(
        (frame) => frame.includes('"session/prompt"') && frame.includes(seedText),
      ),
      "the fresh session is given the earlier turns",
    )

    const again = await client.conversation
      .startFresh(conversationId)
      .then(() => "applied", refusalCode)
    assert.equal(again, "invalid_request")
    const after = await client.conversation.read(conversationId)
    assert.equal(after.handoffs.filter((each) => each.kind === "restart").length, 1)
  },
)
