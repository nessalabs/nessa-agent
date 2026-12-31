import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { STEP_MS, isEnded, replyText, seedConversation } from "../../turns/turns.ts"
import { openPanel } from "../panel.ts"

const PANEL_TABS = '[data-slot="chat-tab"]'

export default story(
  {
    rule: "PANELSEND-002",
    scenario: "panel-sends-a-prompt-to-a-new-tab",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const codex = world.agent("codex")
    const { conversationId } = await seedConversation(
      client,
      (turn) => codex.queueTurn(turn),
      "codex",
      "seed panel aside chat",
      abort,
      "ask",
    )
    const title = "Panel aside chat"
    await client.sessions.rename({ sessionId: conversationId, title })

    const hostWindow = await people.owner.window("chromium", { host: "desktop" })
    const { panel, errors, composer, type } = await openPanel(
      hostWindow.page,
      world.gateway,
      title,
    )
    try {
      await codex.queueTurn({
        steps: [{ do: "text", chunks: ["Working on it."] }, { do: "wait-cancel" }],
      })
      await type("start the long job", "Enter")
      await panel.getByText("Working on it.").first().waitFor({ timeout: STEP_MS })
      assert.equal(
        await panel.getByRole("group", { name: "Message delivery mode" }).count(),
        0,
        "no Queue or Steer switch while an answer runs",
      )
      const joined = "and keep it short"
      await type(joined, "Enter")
      await panel.getByText(`Steered: ${joined}`).first().waitFor({ timeout: STEP_MS })

      const tabs = await panel.locator(PANEL_TABS).count()
      await codex.queueTurn({
        steps: [
          { do: "pause", ms: 4_000 },
          { do: "text", chunks: ["Side job done."] },
          { do: "end" },
        ],
      })
      const aside = "look into something different"
      await type(aside, "ControlOrMeta+Enter")

      const beside = panel.locator(PANEL_TABS).nth(tabs).getByRole("tab")
      await beside.and(panel.locator("[aria-busy=true]")).waitFor({ timeout: STEP_MS })

      const started = await waitFor(
        async () => {
          for (const { sessionId } of (await client.sessions.list()).items) {
            const view = await client.sessions.get({ sessionId })
            const turn = view.messages.find((message) => message.userText === aside)
            if (turn) return { sessionId, turn }
          }
          return undefined
        },
        (found) => found !== undefined && isEnded(found.turn.status),
        abort,
        "the prompt to be answered in a chat of its own",
      )
      assert.ok(started)
      assert.notEqual(started.sessionId, conversationId, "a chat of its own")
      assert.ok(replyText(started.turn).includes("Side job done."))
      assert.equal(await panel.locator(PANEL_TABS).count(), tabs + 1, "one new tab")
      assert.equal((await composer.textContent())?.trim(), "", "the message box is empty")
      await panel.getByText(`Steered: ${joined}`).first().waitFor({ timeout: STEP_MS })
      assert.equal(
        await panel.getByText("Side job done.").count(),
        0,
        "still in this chat",
      )
      await beside.and(panel.locator(":not([aria-busy])")).waitFor({ timeout: STEP_MS })
      const here = await client.sessions.get({ sessionId: conversationId })
      assert.equal(
        here.messages.some((message) => message.userText === aside),
        false,
        "the running chat never got the prompt",
      )
      await panel
        .getByRole("button", { name: "Stop active and queued work" })
        .click({ timeout: STEP_MS })
      assert.deepEqual(errors, [])
    } finally {
      await panel.close()
    }
  },
)
