import assert from "node:assert/strict"
import { advancedMode, closeSettings, waitFor } from "../src/index.ts"
import type { AgentKind, CheckContext } from "../src/index.ts"
import {
  ACCESS_VALUES,
  answerReviewCard,
  chat,
  openChat,
  pickAccessMode,
  waitForAccessMode,
} from "./pages/chat.ts"
import { replyText, seedConversation, sendFromDock, waitForTurn } from "./turns.ts"

const ASKS = [
  {
    do: "permission",
    title: "Report the rows",
    kind: "execute",
    rawInput: { command: "echo rows" },
    allow: [{ do: "text", chunks: ["Ran without asking."] }, { do: "end" }],
    deny: [{ do: "text", chunks: ["Denied."] }, { do: "end" }],
  },
]

export async function fullAllowsWhatTheAgentAsks(
  kind: AgentKind,
  { world, people, abort }: CheckContext,
): Promise<void> {
  const client = await people.owner.app()
  const agent = world.agent(kind)
  const { conversationId } = await seedConversation(
    client,
    (turn) => agent.queueTurn(turn),
    kind,
    "seed a chat with an agent that always asks",
    abort,
    "ask",
  )

  const window = await people.owner.window("chromium")
  try {
    await advancedMode(window.page, abort)
    await closeSettings(window.page, abort)
    const dock = await openChat(window.page, conversationId)
    await pickAccessMode(window.page, dock, "full", abort)
    await waitForAccessMode(client, conversationId, "full", abort)
    await waitFor(
      () => dock.locator(chat.accessShield).getAttribute("data-access-mode"),
      (mode) => mode === ACCESS_VALUES.full,
      abort,
      "access shield to reflect full mode",
    )

    await agent.queueTurn({ steps: ASKS })
    const prompt = "run a command with full access"
    const seen = await sendFromDock(client, conversationId, dock, prompt)
    const { view, turn } = await waitForTurn(
      client,
      conversationId,
      seen,
      prompt,
      abort,
      "full access turn to complete without a review",
    )
    assert.equal(turn.status, "completed")
    assert.equal(view.permissions.length, 0)
    assert.ok(replyText(turn).includes("Ran without asking."))

    await pickAccessMode(window.page, dock, "ask", abort)
    await waitForAccessMode(client, conversationId, "ask", abort)
    await agent.queueTurn({ steps: ASKS })
    const again = "run it again in Ask"
    const before = await sendFromDock(client, conversationId, dock, again)
    await answerReviewCard(client, window.page, conversationId, "deny", abort)
    const asked = await waitForTurn(
      client,
      conversationId,
      before,
      again,
      abort,
      "ask turn to complete after Deny",
    )
    assert.ok(replyText(asked.turn).includes("Denied."))
    assert.deepEqual(window.errors(), [])
  } finally {
    await window.close()
  }
}
