import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import {
  COORDINATOR_JOB,
  COORDINATOR_RULES,
  NEW_SESSION_KEY,
  assertCoordinatorPinned,
  makeChannel,
  sendFromHome,
  switchCoordinator,
} from "../pages/channels.ts"
import { openChat } from "../pages/chat.ts"
import { STEP_MS, replyText, sendFromDock, waitForTurn } from "../turns.ts"

export default story(
  {
    rule: "THREAD-007",
    scenario: "coordinator-on-off-on",
    needs: ["world.local", "agent.mock", "agent.mock.claude", "world.window.chromium"],
    world: { gateway: gateway.local(), agents: { claude: mock.claude() } },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const window = await people.owner.window("chromium")
    const page = window.page

    const made = await makeChannel(page, client, { name: "eval-coord-channel" }, abort)
    const coordinatorId = made.coordinatorSessionId
    assert.ok(typeof coordinatorId === "string")

    const startRow = page.locator(
      `[data-list-group="coordinator"] [data-coordinator-start="${coordinatorId}"]`,
    )
    await waitFor(
      async () =>
        (await startRow.count()) === 1 &&
        (await page
          .locator("[data-list-group]")
          .first()
          .getAttribute("data-list-group")) === "coordinator",
      (offered) => offered,
      abort,
      "the new channel to list its coordinator first before its first message",
    )
    await waitFor(
      async () => (await startRow.getAttribute("aria-selected")) === "true",
      (selected) => selected,
      abort,
      "the new channel to open at its coordinator chat",
    )

    await page.keyboard.press(NEW_SESSION_KEY)
    await waitFor(
      async () => (await startRow.getAttribute("aria-selected")) === "false",
      (left) => left,
      abort,
      "new session to leave the coordinator chat",
    )
    await startRow.click({ timeout: STEP_MS })
    await waitFor(
      async () => (await startRow.getAttribute("aria-selected")) === "true",
      (back) => back,
      abort,
      "clicking the coordinator row to return to its chat",
    )

    await world.agent("claude").queueTurn({
      steps: [{ do: "text", chunks: ["SYS=", "${session.systemPrompt}"] }, { do: "end" }],
    })
    const firstPrompt = "first message to coordinator"
    const firstId = await sendFromHome(page, client, firstPrompt, abort)
    assert.equal(firstId, coordinatorId)
    const firstTurn = await waitForTurn(
      client,
      coordinatorId,
      new Set(),
      firstPrompt,
      abort,
      "the coordinator's first turn to complete",
    )
    assert.equal(firstTurn.turn.status, "completed")
    assert.ok(
      replyText(firstTurn.turn).includes(COORDINATOR_JOB),
      "the coordinator was not told its job",
    )
    for (const rule of COORDINATOR_RULES)
      assert.ok(replyText(firstTurn.turn).includes(rule), `it was not told: ${rule}`)
    assert.equal(await startRow.count(), 0)

    await switchCoordinator(client, made, false, abort)

    await world.agent("claude").queueTurn({
      steps: [{ do: "text", chunks: ["SYS=", "${session.systemPrompt}"] }, { do: "end" }],
    })
    await page.keyboard.press(NEW_SESSION_KEY)
    const threadPrompt = "ordinary thread while coordinator off"
    const threadId = await sendFromHome(page, client, threadPrompt, abort)
    assert.notEqual(threadId, coordinatorId)
    const threadTurn = await waitForTurn(
      client,
      threadId,
      new Set(),
      threadPrompt,
      abort,
      "the ordinary thread turn to complete",
    )
    assert.equal(threadTurn.turn.status, "completed")
    const summary = (await client.sessions.list()).items.find(
      (each) => each.sessionId === threadId,
    )
    assert.equal(summary?.projectId, made.projectId)
    assert.equal(
      replyText(threadTurn.turn).includes(COORDINATOR_JOB),
      false,
      "an ordinary thread started while coordinator is off was told the coordinator job",
    )

    await page.reload()
    await assertCoordinatorPinned(page, made, false, abort)

    await switchCoordinator(client, made, true, abort)
    await page.reload()
    await assertCoordinatorPinned(page, made, true, abort)

    const dock = await openChat(page, coordinatorId)
    await world.agent("claude").queueTurn({
      steps: [{ do: "text", chunks: ["coordinator back on"] }, { do: "end" }],
    })
    const againPrompt = "message coordinator after re-enabling"
    const seenBeforeAgain = await sendFromDock(client, coordinatorId, dock, againPrompt)
    const againTurn = await waitForTurn(
      client,
      coordinatorId,
      seenBeforeAgain,
      againPrompt,
      abort,
      "the coordinator turn after re-enabling to complete",
    )
    assert.equal(againTurn.turn.status, "completed")
    assert.deepEqual(window.errors(), [])
  },
)
