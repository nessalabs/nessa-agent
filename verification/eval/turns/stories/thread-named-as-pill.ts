import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { chat, openChat } from "../pages/chat.ts"
import { STEP_MS, replyText, sendFromDock, waitForTurn } from "../turns.ts"

const STARTED = "Started "

export default story(
  {
    rule: "THREAD-013",
    scenario: "started-thread-is-a-pill",
    needs: ["world.local", "agent.mock", "world.window.chromium"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const { conversationId: parentId } = await client.conversation.create({
      agent: "codex",
    })
    const window = await people.owner.window("chromium")
    const dock = await openChat(window.page, parentId)

    await world.agent("codex").queueTurn({
      steps: [
        {
          do: "tool",
          title: "create_thread",
          call: { server: "nessa-agents", tool: "create_thread", arguments: {} },
          save: "thread",
        },
        { do: "text", chunks: [STARTED, "`${thread.threadId}`", " to do it."] },
        { do: "end" },
      ],
    })
    const prompt = "start a thread"
    const seen = await sendFromDock(client, parentId, dock, prompt)
    const turn = await waitForTurn(
      client,
      parentId,
      seen,
      prompt,
      abort,
      "the turn to end",
    )
    assert.equal(turn.turn.status, "completed")
    const childId = new RegExp(`${STARTED}\`([0-9a-f-]{36})\``, "i").exec(
      replyText(turn.turn),
    )?.[1]
    assert.ok(childId, "the reply did not name the new thread")

    const page = window.page
    const message = page
      .locator('.workspace-message[data-role="agent"]')
      .filter({ has: page.locator(chat.chatPill(childId)) })
      .first()
    await message.waitFor({ state: "visible", timeout: STEP_MS })

    // The full id in backticks is the thread's pill, never the id as code.
    const replyPill = message.locator(`button${chat.chatPill(childId)}`)
    await replyPill.first().waitFor({ state: "visible", timeout: STEP_MS })
    const prose = await message.innerText()
    assert.equal(prose.includes(childId), false, `the id showed as text: ${prose}`)

    // The create_thread step names the thread it made, from its answer alone.
    await message.locator('[data-slot="tool-trace-line"]').click({ timeout: STEP_MS })
    const stepPill = message.locator(
      `[data-slot="tool-trace-step"] ${chat.chatPill(childId)}[data-still]`,
    )
    await stepPill.first().waitFor({ state: "visible", timeout: STEP_MS })

    await replyPill.first().click({ timeout: STEP_MS })
    await waitFor(
      async () =>
        (await page.locator(`${chat.row(childId)}[aria-selected="true"]`).count()) > 0,
      (selected) => selected,
      abort,
      "pressing the reply's pill to bring the new thread to the front",
    )
    assert.deepEqual(window.errors(), [])
  },
)
