import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { chat, chooseRowAction, openChat } from "../pages/chat.ts"
import { STEP_MS, replyText, sendFromDock, waitForTurn } from "../turns.ts"

export default story(
  {
    rule: "AGENTSEL-004",
    scenario: "fork-from-the-row",
    needs: ["world.local", "agent.mock", "world.window.chromium"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const created = await client.conversation.create({ agent: "codex" })
    const sourceId = created.conversationId

    await world.agent("codex").queueTurn({
      steps: [{ do: "text", chunks: ["first answer in source"] }, { do: "end" }],
    })
    const firstPrompt = "first turn in source"
    await client.conversation.submit(client.conversation.prepare(sourceId, firstPrompt))
    const first = await waitForTurn(
      client,
      sourceId,
      new Set(),
      firstPrompt,
      abort,
      "the first source turn to complete",
    )
    assert.equal(first.turn.status, "completed")

    await world.agent("codex").queueTurn({
      steps: [{ do: "text", chunks: ["second answer in source"] }, { do: "end" }],
    })
    const secondPrompt = "second turn in source"
    const seenAfterFirst = new Set(first.view.messages.map((each) => each.executionId))
    await client.conversation.submit(client.conversation.prepare(sourceId, secondPrompt))
    const second = await waitForTurn(
      client,
      sourceId,
      seenAfterFirst,
      secondPrompt,
      abort,
      "the second source turn to complete",
    )
    assert.equal(second.turn.status, "completed")
    const sourceModel = second.view.model

    const window = await people.owner.window("chromium")
    const page = window.page
    await openChat(page, sourceId)

    const beforeForkIds = new Set(
      (await client.conversation.list({})).conversations.map(
        (each) => each.conversationId,
      ),
    )
    await chooseRowAction(page, sourceId, "Fork", abort)
    const forkId = await waitFor(
      async () =>
        (await client.conversation.list({})).conversations.find(
          (each) => !beforeForkIds.has(each.conversationId),
        )?.conversationId,
      (id) => id !== undefined,
      abort,
      "the forked conversation to be listed",
    )
    assert.ok(forkId !== undefined)

    const forked = await client.conversation.read(forkId)
    assert.equal(forked.model, sourceModel)
    const copied = forked.handoffs.find((each) => each.kind === "fork")
    assert.equal(copied?.turns?.length, 2)
    assert.equal(forked.messages.length, 0)

    await page
      .locator(`${chat.handoffLine}[data-handoff="fork"]`)
      .first()
      .waitFor({ state: "visible", timeout: STEP_MS })
    await page
      .getByText("first answer in source")
      .first()
      .waitFor({ state: "visible", timeout: STEP_MS })

    await world.agent("codex").queueTurn({
      steps: [{ do: "text", chunks: ["CARRIED:", "${prompt.text}"] }, { do: "end" }],
    })
    const forkPrompt = "first message inside fork"
    const forkDock = page.locator(chat.dock)
    const seenInFork = await sendFromDock(client, forkId, forkDock, forkPrompt)
    const forkTurn = await waitForTurn(
      client,
      forkId,
      seenInFork,
      forkPrompt,
      abort,
      "the fork's first turn to complete",
    )
    assert.equal(forkTurn.turn.status, "completed")
    const said = replyText(forkTurn.turn)
    assert.ok(said.startsWith("CARRIED:"))
    assert.ok(
      said.includes(JSON.stringify(firstPrompt)),
      "the fork's first turn did not carry the source's earlier turns",
    )
    await page
      .locator('.workspace-message[data-role="agent"]:visible')
      .filter({ hasText: "CARRIED:" })
      .filter({ hasText: forkPrompt })
      .first()
      .waitFor({ state: "visible", timeout: STEP_MS })

    const sourceAfter = await client.conversation.read(sourceId)
    assert.equal(sourceAfter.messages.length, 2)
    assert.deepEqual(window.errors(), [])
  },
)
