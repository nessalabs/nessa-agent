import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { chat, openChat, pickModel } from "../pages/chat.ts"
import { listedModels, type ListedModel } from "../pages/listed-models.ts"
import { STEP_MS, replyText, sendFromDock, waitForTurn } from "../turns.ts"
import { newChat, sendText } from "../../src/client-steps.ts"

const CODEX_MODEL = "gpt-6-astra"
const CLAUDE_MODEL = "claude-sonnet-5"

function modelDisplayName(listed: readonly ListedModel[], modelId: string): string {
  const found = listed.find((each) => each.modelId === modelId)
  assert.ok(found !== undefined, `the gateway lists no model ${modelId}`)
  return found.displayName
}

export default story(
  {
    rule: "AGENTSEL-004",
    scenario: "switch-from-the-picker",
    needs: ["world.local", "agent.mock", "agent.mock.claude", "world.window.chromium"],
    world: {
      gateway: gateway.local(),
      agents: { codex: mock.codex(), claude: mock.claude() },
    },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const listed = await listedModels(client)
    const ownName = modelDisplayName(listed, CODEX_MODEL)
    const targetName = modelDisplayName(listed, CLAUDE_MODEL)
    const created = await newChat(client, { agent: "codex" })
    const conversationId = created.sessionId

    await world.agent("codex").queueTurn({
      steps: [{ do: "text", chunks: ["first codex answer"] }, { do: "end" }],
    })
    const firstPrompt = "first turn before switch"
    await sendText(client, conversationId, firstPrompt)
    const before = await waitForTurn(
      client,
      conversationId,
      new Set(),
      firstPrompt,
      abort,
      "the initial codex turn to complete",
    )
    assert.equal(before.turn.status, "completed")
    assert.equal(before.view.model, CODEX_MODEL)

    const window = await people.owner.window("chromium")
    const page = window.page
    const dock = await openChat(page, conversationId)
    const switchLine = page.locator(`${chat.handoffLine}[data-handoff="switch"]`)

    const assertUnswitched = async () => {
      const view = await client.sessions.get({ sessionId: conversationId })
      assert.equal(view.model, CODEX_MODEL)
      assert.equal(view.handoffs.length, 0)
      assert.equal(await switchLine.count(), 0)
    }

    await pickModel(page, dock, targetName)
    await assertUnswitched()

    await pickModel(page, dock, ownName)
    await assertUnswitched()

    await pickModel(page, dock, targetName)
    await assertUnswitched()

    await world.agent("claude").queueTurn({
      steps: [{ do: "text", chunks: ["CARRIED:", "${prompt.text}"] }, { do: "end" }],
    })
    const afterSwitchPrompt = "message after switching to claude"
    const seenBeforeSwitch = await sendFromDock(
      client,
      conversationId,
      dock,
      afterSwitchPrompt,
    )

    await waitFor(
      async () => {
        const view = await client.sessions.get({ sessionId: conversationId })
        return (
          view.model === CLAUDE_MODEL &&
          view.handoffs.filter((each) => each.kind === "switch").length === 1 &&
          view.handoffs.some(
            (each) => each.kind === "switch" && each.to?.agent === "claude",
          )
        )
      },
      (switched) => switched,
      abort,
      "the conversation to switch to claude once",
    )

    await switchLine.first().waitFor({ state: "visible", timeout: STEP_MS })
    const switchedTurn = await waitForTurn(
      client,
      conversationId,
      seenBeforeSwitch,
      afterSwitchPrompt,
      abort,
      "the turn after switch to complete on claude",
    )
    assert.equal(switchedTurn.turn.status, "completed")
    const said = replyText(switchedTurn.turn)
    assert.ok(said.startsWith("CARRIED:"))
    assert.ok(
      said.includes(JSON.stringify(firstPrompt)),
      "the first turn after switch did not carry the earlier turn",
    )
    await page
      .locator('.workspace-message[data-role="agent"]:visible')
      .filter({ hasText: "CARRIED:" })
      .filter({ hasText: afterSwitchPrompt })
      .first()
      .waitFor({ state: "visible", timeout: STEP_MS })
    assert.deepEqual(window.errors(), [])
  },
)
