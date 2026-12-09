import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import {
  COORDINATOR_JOB,
  assertCoordinatorPinned,
  sendFromHome,
  switchCoordinator,
} from "../pages/channels.ts"
import { STEP_MS, replyText, waitForTurn } from "../turns.ts"

export default story(
  {
    rule: "THREAD-007",
    scenario: "conversations-channel-coordinator",
    needs: ["world.local", "agent.mock", "agent.mock.claude", "world.window.chromium"],
    world: { gateway: gateway.local(), agents: { claude: mock.claude() } },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const ordinary = await client.conversation.create({ agent: "claude" })
    await world.agent("claude").queueTurn({
      steps: [{ do: "text", chunks: ["ordinary seed"] }, { do: "end" }],
    })
    const seedPrompt = "ordinary chat in conversations"
    await client.conversation.submit(
      client.conversation.prepare(ordinary.conversationId, seedPrompt),
    )
    const seed = await waitForTurn(
      client,
      ordinary.conversationId,
      new Set(),
      seedPrompt,
      abort,
      "the ordinary conversation seed to complete",
    )
    assert.equal(seed.turn.status, "completed")

    const builtIn = (await client.channels.list()).channels.find(
      (each) => each.channelId === "default",
    )
    assert.ok(builtIn !== undefined)
    assert.equal(builtIn.coordinatorOn, true)
    const coordinatorId = builtIn.coordinatorConversationId
    assert.ok(typeof coordinatorId === "string")
    assert.notEqual(ordinary.conversationId, coordinatorId)

    const conversations = { ...builtIn, windowId: "gateway-conversations" }
    const window = await people.owner.window("chromium")
    const page = window.page

    await page
      .locator(".workspace-sidebar nav")
      .getByText("Conversations", { exact: true })
      .first()
      .click({ timeout: STEP_MS })

    const startRow = page.locator(
      `[data-list-group="coordinator"] [data-coordinator-start="${coordinatorId}"]`,
    )
    const begunRow = page.locator(
      `[data-list-group="coordinator"] [data-session-row="${coordinatorId}"]`,
    )
    await waitFor(
      async () =>
        ((await startRow.count()) === 1 || (await begunRow.count()) > 0) &&
        (await page
          .locator("[data-list-group]")
          .first()
          .getAttribute("data-list-group")) === "coordinator",
      (offered) => offered,
      abort,
      "Conversations to list its coordinator first",
    )

    const listedOwn = (await client.conversation.list({})).conversations.find(
      (each) => each.conversationId === ordinary.conversationId,
    )
    assert.equal(listedOwn?.channelId, undefined)

    if ((await startRow.count()) === 1) {
      await startRow.click({ timeout: STEP_MS })
      await world.agent("claude").queueTurn({
        steps: [
          { do: "text", chunks: ["SYS=", "${session.systemPrompt}"] },
          { do: "end" },
        ],
      })
      const coordPrompt = "start conversations coordinator"
      const openedId = await sendFromHome(page, coordPrompt, abort)
      assert.equal(openedId, coordinatorId)
      const coordTurn = await waitForTurn(
        client,
        coordinatorId,
        new Set(),
        coordPrompt,
        abort,
        "Conversations coordinator turn to complete",
      )
      assert.equal(coordTurn.turn.status, "completed")
      assert.ok(
        replyText(coordTurn.turn).includes(COORDINATOR_JOB),
        "Conversations coordinator was not told its job",
      )
    }

    await switchCoordinator(page, client, conversations, false, abort)
    await assertCoordinatorPinned(page, conversations, false, abort)
    await switchCoordinator(page, client, conversations, true, abort)
    await assertCoordinatorPinned(page, conversations, true, abort)
    assert.deepEqual(window.errors(), [])
  },
)
