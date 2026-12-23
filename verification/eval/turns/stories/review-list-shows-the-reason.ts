import assert from "node:assert/strict"
import { gateway, mock, story } from "../../src/index.ts"
import { answerReviewCard, chat, openChat } from "../pages/chat.ts"
import { STEP_MS, seedConversation, sendFromDock, waitForTurn } from "../turns.ts"

const COMMAND = "cargo test -p nessa-retry"
const REASON = "Check the retry fix \u202Ebefore I commit"
const SHOWN = "Check the retry fix \uFFFDbefore I commit"

export default story(
  {
    rule: "REVIEW-008",
    scenario: "reason-shown-in-the-list",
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
      "seed review reason chat",
      abort,
      "ask",
    )
    const window = await people.owner.window("chromium")
    const { page } = window
    const dock = await openChat(page, conversationId)

    const ask = (input: object) =>
      codex.queueTurn({
        steps: [
          {
            do: "permission",
            title: "mcp.nessa.shell",
            kind: "execute",
            rawInput: { server: "nessa", tool: "shell", arguments: input },
            allow: [{ do: "text", chunks: ["allowed"] }, { do: "end" }],
            deny: [{ do: "text", chunks: ["denied"] }, { do: "end" }],
          },
        ],
      })
    const line = page.locator(".agents-request .agents-request-command").first()
    const showAgents = () => page.keyboard.press("ControlOrMeta+Shift+KeyA")
    const settle = async (
      seen: Awaited<ReturnType<typeof sendFromDock>>,
      text: string,
    ) => {
      await page.keyboard.press("Escape")
      await page
        .locator(".workspace-overview-layer[data-open]")
        .waitFor({ state: "detached", timeout: STEP_MS })
      await openChat(page, conversationId)
      await answerReviewCard(client, page, conversationId, "deny", abort)
      await waitForTurn(client, conversationId, seen, text, abort, `${text} to settle`)
    }

    await ask({ command: COMMAND, reason: REASON })
    const withReason = "run it with a reason"
    const first = await sendFromDock(client, conversationId, dock, withReason)
    const card = page.locator(`${chat.focusedPane} ${chat.approvalCard}`).first()
    await card.getByText(COMMAND).first().waitFor({ timeout: STEP_MS })
    await card.getByText(SHOWN).first().waitFor({ timeout: STEP_MS })

    await showAgents()
    const row = page.locator(".agents-request").first()
    await row.getByText(SHOWN).waitFor({ timeout: STEP_MS })
    assert.equal(await row.getByText(COMMAND).count(), 0)
    await row.getByText(SHOWN).click({ timeout: STEP_MS })
    await page
      .locator(".agents-peek .workspace-approval-command", { hasText: COMMAND })
      .first()
      .waitFor({ timeout: STEP_MS })
    await settle(first, withReason)

    await ask({ command: COMMAND })
    const without = "run it with no reason"
    const second = await sendFromDock(client, conversationId, dock, without)
    await card.getByText(COMMAND).first().waitFor({ timeout: STEP_MS })
    await showAgents()
    await line.filter({ hasText: COMMAND }).waitFor({ timeout: STEP_MS })
    await settle(second, without)
    assert.deepEqual(window.errors(), [])
  },
)
