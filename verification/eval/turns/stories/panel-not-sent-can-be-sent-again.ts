import assert from "node:assert/strict"
import { readFileSync } from "node:fs"
import { gatewayHost } from "../../src/desktop-host.mjs"
import { gateway, mock, story } from "../../src/index.ts"
import {
  STEP_MS,
  leaveUnsent,
  replyText,
  seedConversation,
  waitForTurn,
} from "../turns.ts"

const TITLE = "Panel not sent"

export default story(
  {
    rule: "TURN-019",
    scenario: "panel-sends-again",
    needs: ["world.local", "agent.mock", "world.window.chromium", "world.window.host"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const served = world.gateway
    assert.ok(served)
    const client = await people.owner.app()
    const codex = world.agent("codex")
    const { conversationId } = await seedConversation(
      client,
      (turn) => codex.queueTurn(turn),
      "codex",
      "seed panel not-sent conversation",
      abort,
    )
    await client.sessions.rename({ sessionId: conversationId, title: TITLE })
    const { waiting, nextReply } = await leaveUnsent(client, codex, conversationId, abort)

    const host = await people.owner.window("chromium", { host: "desktop" })
    const panel = await host.page.context().newPage()
    const errors: string[] = []
    panel.on("pageerror", (error) => errors.push(error.message))
    panel.on("console", (line) => {
      if (line.type() === "error") errors.push(line.text())
    })
    try {
      await panel.setViewportSize({ width: 420, height: 760 })
      await panel.addInitScript(gatewayHost, {
        endpoint: served.url.replace(/^http/, "ws"),
        credential: readFileSync(served.appTokenFile, "utf8").trim(),
        panel: true,
      })
      await panel.goto(`${new URL(host.page.url()).origin}/index.html`, {
        waitUntil: "domcontentloaded",
        timeout: 60_000,
      })
      await panel.locator('[data-slot="chat-tabs-messages"]').click({ timeout: 60_000 })
      await panel
        .locator("[data-slot=conversation-history-item]", { hasText: TITLE })
        .first()
        .click({ timeout: STEP_MS })
      const row = panel.locator("[data-message-not-sent]")
      await row.waitFor({ state: "visible", timeout: STEP_MS })
      assert.match((await row.innerText()).trim(), /^Not sent\s*·\s*Send again$/)
      await panel.getByText(nextReply).first().waitFor({ timeout: STEP_MS })

      const draft = "a draft that stays"
      const composer = panel.locator('.nessa-panel [data-slot="chat-composer-editor"]')
      await composer.click({ timeout: STEP_MS })
      await panel.keyboard.type(draft)
      const again = "Answered the message sent again."
      await codex.queueTurn({ steps: [{ do: "text", chunks: [again] }, { do: "end" }] })
      const before = await client.sessions.get({ sessionId: conversationId })
      const seen = new Set(before.messages.map((each) => each.turnId))
      await row.getByRole("button", { name: "Send again" }).click({ timeout: STEP_MS })
      const sent = await waitForTurn(
        client,
        conversationId,
        seen,
        waiting,
        abort,
        "the message sent again from the panel to be answered",
      )
      assert.equal(replyText(sent.turn), again)
      await panel.getByText(again).first().waitFor({ timeout: STEP_MS })
      assert.equal((await composer.innerText()).trim(), draft)
      assert.deepEqual(errors, [])
    } finally {
      await panel.close()
    }
  },
)
