import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { openChat } from "../pages/chat.ts"
import {
  STEP_MS,
  replyText,
  seedConversation,
  waitForTurn,
} from "../turns.ts"

const OVERLOADED = "Provider overloaded (529). Try again shortly."

export default story(
  {
    rule: "TURN-018",
    scenario: "not-sent-can-be-sent-again",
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
      "seed not-sent conversation",
      abort,
    )
    const send = (text: string) =>
      client.conversation.submit(client.conversation.prepare(conversationId, text))
    const messageOf = async (text: string) => {
      const view = await client.conversation.read(conversationId)
      return view.messages.find((each) => each.userText === text)
    }

    const failing = "message that fails while another waits"
    const waiting = "message waiting behind the failure"
    const next = "message that goes past them both"
    await codex.queueTurn({
      steps: [
        { do: "pause", ms: 2_500 },
        { do: "fail", message: OVERLOADED },
      ],
    })
    await send(failing)
    await waitFor(
      () => messageOf(failing),
      (message) => message?.status === "running",
      abort,
      "the first message to run",
    )
    await send(waiting)
    await waitFor(
      () => messageOf(waiting),
      (message) => message?.status === "cancelled" && message.retryOwed === true,
      abort,
      "the waiting message to be owed after the failure ahead of it",
    )
    const nextReply = "Answered the newer message."
    await codex.queueTurn({
      steps: [{ do: "text", chunks: [nextReply] }, { do: "end" }],
    })
    await send(next)
    const left = await waitFor(
      () => messageOf(waiting),
      (message) => message?.notSent === true,
      abort,
      "the message left behind to read as not sent",
    )
    assert.equal(left?.retryOwed, undefined)
    assert.equal((await messageOf(failing))?.notSent, undefined)

    const window = await people.owner.window("chromium")
    try {
      const dock = await openChat(window.page, conversationId)
      const row = window.page
        .locator('[data-role="user"]', { hasText: waiting })
        .locator("[data-message-not-sent]")
      await row.waitFor({ state: "visible", timeout: STEP_MS })
      assert.match((await row.innerText()).trim(), /^Not sent\s*·\s*Send again$/)
      await window.page.getByText(nextReply).first().waitFor({ timeout: STEP_MS })

      const again = "Answered the message sent again."
      await codex.queueTurn({
        steps: [{ do: "text", chunks: [again] }, { do: "end" }],
      })
      const before = await client.conversation.read(conversationId)
      const seen = new Set(before.messages.map((each) => each.executionId))
      await row.getByRole("button", { name: "Send again" }).click({ timeout: STEP_MS })
      const sent = await waitForTurn(
        client,
        conversationId,
        seen,
        waiting,
        abort,
        "the message sent again to be answered",
      )
      assert.equal(sent.turn.status, "completed")
      assert.equal(replyText(sent.turn), again)
      await window.page.getByText(again).first().waitFor({ timeout: STEP_MS })
      await dock.waitFor({ state: "visible", timeout: STEP_MS })
      assert.deepEqual(window.errors(), [])
    } finally {
      await window.close()
    }
  },
)
