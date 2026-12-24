import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { openChat, waitForAccessMode } from "../pages/chat.ts"
import { STEP_MS, replyText, seedConversation, waitForTurn } from "../turns.ts"
import { sendText } from "../../src/client-steps.ts"

const ACCESS = {
  access: "auto",
  reason: "The eval toolchain installs outside the project.",
} as const

const RAN_AT = ", ran at "

function modeFromReply(text: string): string | undefined {
  const at = text.lastIndexOf(RAN_AT)
  return at < 0 ? undefined : text.slice(at + RAN_AT.length).trim()
}

export default story(
  {
    rule: "ACCESS-004",
    scenario: "approve-raises-the-chat",
    needs: ["world.local", "agent.mock", "world.window.chromium"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const codex = world.agent("codex")
    const { conversationId, firstTurn } = await seedConversation(
      client,
      (turn) => codex.queueTurn(turn),
      "codex",
      "seed access-request conversation",
      abort,
      "ask",
    )

    const window = await people.owner.window("chromium")
    await openChat(window.page, conversationId)

    await codex.queueTurn({
      steps: [
        {
          do: "tool",
          title: "Request access",
          call: {
            server: "nessa-agents",
            tool: "request_access",
            arguments: ACCESS,
          },
          save: "requested",
        },
        {
          do: "text",
          chunks: [
            "Requested access: ",
            "${requested.askId}",
            RAN_AT,
            "${configuration.mode}",
          ],
        },
        { do: "end" },
      ],
    })

    const asking = "request auto access for toolchain"
    await sendText(client, conversationId, asking)
    const { view: askedView, turn: askingTurn } = await waitForTurn(
      client,
      conversationId,
      new Set([firstTurn.executionId]),
      asking,
      abort,
      "access-request turn to complete",
    )
    assert.equal(askingTurn.status, "completed")

    const rowAsk = async () => {
      const { conversations } = await client.calls.sessions.list()
      return conversations.find((each) => each.conversationId === conversationId)?.ask
    }
    const ask = await waitFor(
      rowAsk,
      (found) => found?.access !== undefined,
      abort,
      "list row to carry the access request",
    )
    assert.ok(ask?.access)
    assert.equal(ask.access.mode, ACCESS.access)
    assert.equal(ask.access.grants.length, 3)
    assert.equal(ask.question, "Allow auto approval in this chat?")
    assert.deepEqual(
      ask.choices.map((each) => each.label),
      ["Approve", "Not now"],
    )
    assert.equal(ask.recommended, 1)
    assert.equal(ask.reason, ACCESS.reason)

    const card = window.page.locator(`[data-access-request="${ACCESS.access}"]`).first()
    await card.waitFor({ state: "visible", timeout: STEP_MS })
    assert.ok((await card.getByText(ask.question).count()) > 0)
    assert.ok((await card.getByText(ACCESS.reason).count()) > 0)
    assert.equal(await card.locator("[data-slot=access-request-grants]").count(), 0)
    assert.equal(
      (await client.calls.sessions.get({ conversationId })).approvalMode,
      "ask",
    )

    await codex.queueTurn({
      steps: [
        {
          do: "text",
          chunks: [
            "Approved access: ",
            "${prompt.text}",
            RAN_AT,
            "${configuration.mode}",
          ],
        },
        { do: "end" },
      ],
    })
    await card
      .getByRole("button", { name: "Approve", exact: true })
      .click({ timeout: STEP_MS })
    await waitForAccessMode(client, conversationId, ACCESS.access, abort)

    const { turn: approvedTurn } = await waitForTurn(
      client,
      conversationId,
      new Set(askedView.messages.map((each) => each.executionId)),
      "Approve",
      abort,
      "Approve turn to complete at raised access",
    )
    assert.equal(approvedTurn.status, "completed")
    const beforeMode = modeFromReply(replyText(askingTurn))
    const afterMode = modeFromReply(replyText(approvedTurn))
    assert.ok(beforeMode && afterMode)
    assert.notEqual(afterMode, beforeMode)

    const grantItems = card.locator("[data-slot=access-request-grants] li")
    const listed = await waitFor(
      () => grantItems.allTextContents(),
      (lines) => lines.length === 3,
      abort,
      "approved card to list the three allowed grants",
    )
    assert.deepEqual(listed, ask.access.grants)
    assert.equal(await card.getByRole("button").count(), 0)
    await waitFor(
      rowAsk,
      (current) => current === undefined,
      abort,
      "list row to drop the approved access request",
    )
    assert.deepEqual(window.errors(), [])
  },
)
