import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { gateway, mock, story } from "../../src/index.ts"
import { chat, openChat } from "../pages/chat.ts"
import { STEP_MS, replyText, sendFromDock, waitForTurn } from "../turns.ts"

export default story(
  {
    rule: "AGENTSEL-004",
    scenario: "racing-forks-make-one",
    needs: ["world.local", "agent.mock", "world.window.chromium"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const created = await client.conversation.create({ agent: "codex" })
    const sourceId = created.conversationId

    await world.agent("codex").queueTurn({
      steps: [{ do: "text", chunks: ["first answer before race"] }, { do: "end" }],
    })
    const firstPrompt = "first turn before racing forks"
    await client.conversation.submit(client.conversation.prepare(sourceId, firstPrompt))
    const first = await waitForTurn(
      client,
      sourceId,
      new Set(),
      firstPrompt,
      abort,
      "the first turn to complete",
    )
    assert.equal(first.turn.status, "completed")

    await world.agent("codex").queueTurn({
      steps: [{ do: "text", chunks: ["second answer before race"] }, { do: "end" }],
    })
    const secondPrompt = "second turn before racing forks"
    const seenAfterFirst = new Set(first.view.messages.map((each) => each.executionId))
    await client.conversation.submit(client.conversation.prepare(sourceId, secondPrompt))
    const second = await waitForTurn(
      client,
      sourceId,
      seenAfterFirst,
      secondPrompt,
      abort,
      "the second turn to complete",
    )
    assert.equal(second.turn.status, "completed")

    const racedId = randomUUID()
    const racedRequest = randomUUID()
    const racers = await Promise.all([
      people.owner.connect({ app: true }),
      people.owner.connect({ app: true }),
      people.owner.connect({ app: true }),
    ])
    let raced: readonly PromiseSettledResult<{ readonly conversationId: string }>[]
    try {
      raced = await Promise.allSettled([
        racers[0].conversation.fork(sourceId, {
          conversationId: racedId,
          requestId: racedRequest,
        }),
        racers[1].conversation.fork(sourceId, {
          conversationId: racedId,
          requestId: racedRequest,
        }),
        racers[2].conversation.fork(sourceId, {
          conversationId: racedId,
          requestId: randomUUID(),
        }),
      ])
    } finally {
      await Promise.allSettled(racers.map((each) => each.close()))
    }
    assert.equal(
      raced[2].status === "fulfilled" &&
        raced.slice(0, 2).some((each) => each.status === "fulfilled"),
      false,
      "two distinct requests both created the raced fork",
    )
    assert.ok(
      raced.some((each) => each.status === "fulfilled"),
      "every raced fork request was refused",
    )
    for (const outcome of raced) {
      if (outcome.status === "fulfilled") {
        assert.equal(outcome.value.conversationId, racedId)
      }
    }

    const owner = raced[2].status === "fulfilled" ? "other" : "first"
    if (owner === "first") {
      const retry = await client.conversation.fork(sourceId, {
        conversationId: racedId,
        requestId: racedRequest,
      })
      assert.equal(retry.conversationId, racedId)
    }

    const late = await client.conversation
      .fork(sourceId, { conversationId: racedId, requestId: randomUUID() })
      .then(
        (made) => made,
        (error: unknown) => error,
      )
    assert.ok(late instanceof Error, "a later fork from another request succeeded")
    assert.equal((late as { readonly code?: unknown }).code, "submission_conflict")

    const racedView = await client.conversation.read(racedId)
    const racedForks = racedView.handoffs.filter((each) => each.kind === "fork")
    assert.equal(racedForks.length, 1)
    assert.equal(racedForks[0].turns?.length, 2)

    const window = await people.owner.window("chromium")
    const page = window.page
    const dock = await openChat(page, racedId)
    await page
      .locator(`${chat.handoffLine}[data-handoff="fork"]`)
      .first()
      .waitFor({ state: "visible", timeout: STEP_MS })

    await world.agent("codex").queueTurn({
      steps: [{ do: "text", chunks: ["CARRIED:", "${prompt.text}"] }, { do: "end" }],
    })
    const inRacedPrompt = "message inside raced fork"
    const seenInRaced = await sendFromDock(client, racedId, dock, inRacedPrompt)
    const racedTurn = await waitForTurn(
      client,
      racedId,
      seenInRaced,
      inRacedPrompt,
      abort,
      "the raced fork's first turn to complete",
    )
    assert.equal(racedTurn.turn.status, "completed")
    const said = replyText(racedTurn.turn)
    assert.ok(said.startsWith("CARRIED:"))
    assert.ok(said.includes(JSON.stringify(firstPrompt)))
    await page
      .locator('.workspace-message[data-role="agent"]:visible')
      .filter({ hasText: "CARRIED:" })
      .filter({ hasText: inRacedPrompt })
      .first()
      .waitFor({ state: "visible", timeout: STEP_MS })

    const sourceAfter = await client.conversation.read(sourceId)
    assert.equal(sourceAfter.messages.length, 2)
    assert.deepEqual(window.errors(), [])
  },
)
