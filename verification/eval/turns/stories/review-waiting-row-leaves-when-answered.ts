import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { answerReviewCard, chat, openChat } from "../pages/chat.ts"
import {
  STEP_MS,
  replyText,
  seedConversation,
  sendFromDock,
  waitForTurn,
} from "../turns.ts"

export default story(
  {
    rule: "REVIEW-005",
    scenario: "waiting-row-leaves-when-answered",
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
      "seed waiting-row conversation",
      abort,
      "ask",
    )

    const window = await people.owner.window("chromium")
    const dock = await openChat(window.page, conversationId)

    const allowedReply = "Answered after opening from Needs you."
    await codex.queueTurn({
      steps: [
        {
          do: "permission",
          title: "Report the rows",
          kind: "execute",
          rawInput: { command: "echo rows" },
          allow: [{ do: "text", chunks: [allowedReply] }],
          deny: [{ do: "text", chunks: ["Denied."] }],
        },
        { do: "end" },
      ],
    })

    const prompt = "trigger waiting review under Needs you"
    const seen = await sendFromDock(client, conversationId, dock, prompt)

    const group = window.page.locator(chat.needsYou)
    const row = group.locator(chat.row(conversationId))
    await row.waitFor({ state: "visible", timeout: STEP_MS })

    const drawn = await group.evaluate((element) => ({
      role: element.getAttribute("role"),
      controls: Array.from(element.querySelectorAll("button, input, textarea"))
        .filter((control) => !control.closest("[data-session-row]"))
        .map((control) => control.getAttribute("aria-label") ?? control.textContent),
      asks: element.querySelectorAll(".workspace-approval-command, .workspace-question")
        .length,
    }))
    assert.equal(drawn.role, "listbox")
    assert.deepEqual(drawn.controls, [])
    assert.equal(drawn.asks, 0)

    await row.click({ timeout: STEP_MS })
    await answerReviewCard(
      client,
      window.page,
      conversationId,
      "allow",
      abort,
      "Report the rows",
    )

    const { turn } = await waitForTurn(
      client,
      conversationId,
      seen,
      prompt,
      abort,
      "waiting-row turn to complete",
    )
    assert.equal(turn.status, "completed")
    assert.ok(replyText(turn).includes(allowedReply))
    await window.page.getByText(allowedReply).first().waitFor({ timeout: STEP_MS })
    await waitFor(
      () => row.count(),
      (count) => count === 0,
      abort,
      "answered row to leave Needs you",
    )
    assert.deepEqual(window.errors(), [])
  },
)
