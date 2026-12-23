import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { openChat } from "../pages/chat.ts"
import { STEP_MS, seedConversation, sendFromDock } from "../turns.ts"

const OVERLOADED = "Provider overloaded (529). Try again shortly."

export default story(
  {
    rule: "TURN-006",
    scenario: "retried-once-shown-once",
    needs: ["world.local", "agent.mock", "world.window.chromium"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const codex = world.agent("codex")
    const { conversationId } = await seedConversation(
      client,
      (turn) => codex.queueTurn(turn),
      "codex",
      "seed retry-row conversation",
      abort,
    )

    const window = await people.owner.window("chromium")
    const dock = await openChat(window.page, conversationId)

    await codex.queueTurn({ steps: [{ do: "fail", message: OVERLOADED }] })
    const prompt = "passing failure recovered on retry"
    const seen = await sendFromDock(client, conversationId, dock, prompt)

    await waitFor(
      async () => {
        const view = await client.calls.sessions.get({ conversationId })
        return view.messages.find(
          (each) =>
            !seen.has(each.executionId) &&
            each.userText === prompt &&
            each.retryOwed === true &&
            each.retryAtMs !== undefined,
        )
      },
      (owed) => owed !== undefined,
      abort,
      "passing failure to be marked retryOwed with retryAtMs",
    )

    const bubble = window.page.locator('[data-role="user"]', { hasText: prompt })
    const caption = bubble.locator("[data-retry]")
    await window.page.getByText("Retrying").first().waitFor({ timeout: STEP_MS })

    const tries = await waitFor(
      async () => {
        const view = await client.calls.sessions.get({ conversationId })
        const matching = view.messages.filter(
          (each) => !seen.has(each.executionId) && each.userText === prompt,
        )
        return matching.length >= 2 &&
          matching[matching.length - 1]?.status === "completed"
          ? matching
          : undefined
      },
      (found) => found !== undefined,
      abort,
      "gateway retry of passing failure to complete",
    )
    assert.ok(tries)
    assert.equal(tries.length, 2)
    assert.equal(tries[1].resumedFrom, tries[0].executionId)
    assert.equal(
      tries.some((each) => each.retryOwed),
      false,
    )

    await waitFor(
      async () =>
        (await caption.count()) > 0 ? await caption.getAttribute("data-retry") : null,
      (phase) => phase === "recovered",
      abort,
      "retry caption to settle as recovered",
    )
    assert.equal((await caption.innerText()).trim(), "Retried 1 time")
    assert.equal(await bubble.locator(".workspace-bubble").count(), 1)
    await window.page.getByText("Mock reply.").first().waitFor({ timeout: STEP_MS })
    assert.equal(
      await window.page
        .locator('[data-turn-terminal="failed"]', { hasText: OVERLOADED })
        .count(),
      0,
    )

    await caption.locator("button").click({ timeout: STEP_MS })
    const reasons = await bubble.locator("[data-retry-errors] li").allInnerTexts()
    assert.equal(reasons.length, 1)
    assert.ok(reasons[0].includes("Provider overloaded"))
    await caption.locator("button").click({ timeout: STEP_MS })
    assert.deepEqual(window.errors(), [])
  },
)
