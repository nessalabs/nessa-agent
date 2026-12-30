import assert from "node:assert/strict"
import { readFileSync } from "node:fs"
import { sendText } from "../../src/client-steps.ts"
import { gatewayHost } from "../../src/desktop-host.mjs"
import { gateway, mock, story } from "../../src/index.ts"
import { STEP_MS, seedConversation } from "../../turns/turns.ts"

const PANEL_MESSAGES = '[data-slot="chat-tabs-messages"]'
const PANEL_LIST_ROW = "[data-slot=conversation-history-item]"

type Status = "pending" | "in_progress" | "done"

const plan = (...steps: [string, Status][]) => ({
  do: "tool" as const,
  title: "Update plan",
  call: {
    server: "nessa-agents",
    tool: "update_plan",
    arguments: { steps: steps.map(([text, status]) => ({ text, status })) },
  },
})

export default story(
  {
    rule: "CHATVIEW-012",
    scenario: "plan-shows-in-the-panel",
    needs: ["world.local", "agent.mock", "world.window.chromium", "world.window.host"],
    world: { gateway: gateway.local(), agents: { kiro: mock.kiro() } },
  },
  async ({ world, people, abort }) => {
    const served = world.gateway
    assert.ok(served, "local gateway is running")
    const client = await people.owner.app()
    const kiro = world.agent("kiro")
    const { conversationId } = await seedConversation(
      client,
      (turn) => kiro.queueTurn(turn),
      "kiro",
      "seed panel plan chat",
      abort,
    )
    const title = "Panel plan chat"
    await client.sessions.rename({ sessionId: conversationId, title })
    const listed = async () =>
      new Set(
        (await client.sessions.get({ sessionId: conversationId })).messages.map(
          (each) => each.turnId,
        ),
      )
    const hostWindow = await people.owner.window("chromium", { host: "desktop" })
    const credential = readFileSync(served.appTokenFile, "utf8").trim()
    const panel = await hostWindow.page.context().newPage()
    const errors: string[] = []
    panel.on("pageerror", (error) => errors.push(error.message))
    try {
      await panel.setViewportSize({ width: 420, height: 760 })
      await panel.addInitScript(gatewayHost, {
        endpoint: served.url.replace(/^http/, "ws"),
        credential,
        panel: true,
      })
      await panel.goto(`${new URL(hostWindow.page.url()).origin}/index.html`, {
        waitUntil: "domcontentloaded",
        timeout: 60_000,
      })
      await panel.locator(PANEL_MESSAGES).click({ timeout: STEP_MS })
      await panel
        .locator(PANEL_LIST_ROW)
        .filter({ hasText: title })
        .first()
        .click({ timeout: STEP_MS })

      await kiro.queueTurn({
        steps: [
          plan(
            ["Read the test", "done"],
            ["Write the fix", "in_progress"],
            ["Run it", "pending"],
          ),
          { do: "wait-cancel" },
        ],
      })
      const before = await listed()
      await sendText(client, conversationId, "work through it")
      const running = panel.locator('[data-plan-state="running"]')
      await running.getByText("Step 2 of 3").waitFor({ timeout: STEP_MS })
      await running.getByText("Write the fix").waitFor({ timeout: STEP_MS })
      assert.equal(await running.getByText("Run it").count(), 0)
      await running.getByRole("button", { name: "Show all" }).click({ timeout: STEP_MS })
      assert.equal(await running.locator('[data-slot="plan-step"]').count(), 3)
      await running.getByRole("button", { name: "Hide" }).click({ timeout: STEP_MS })

      const { messages } = await client.sessions.get({ sessionId: conversationId })
      const working = messages.find((each) => !before.has(each.turnId))
      assert.ok(working)
      await client.sessions.stopTurn({
        sessionId: conversationId,
        turnId: working.turnId,
      })
      const over = panel.locator('[data-plan-state="over"]')
      await over.getByText("Stopped at step 2 of 3").waitFor({ timeout: STEP_MS })
      assert.equal(await running.count(), 0)

      await kiro.queueTurn({
        steps: [
          plan(["Write the fix", "in_progress"], ["Run it", "pending"]),
          plan(["Write the fix", "done"], ["Run it", "done"]),
          { do: "text", chunks: ["Finished."] },
          { do: "end" },
        ],
      })
      await sendText(client, conversationId, "finish it")
      await over.getByText("All 2 steps done").waitFor({ timeout: STEP_MS })
      assert.equal(await over.count(), 2)
      assert.equal(await panel.getByText(/^(Ran|Running)/).count(), 0)
      const again = over.last().getByRole("button")
      await again.focus()
      for (const words of ["Hide", "Show all"]) {
        await panel.keyboard.press("Enter")
        await panel.locator("button:focus", { hasText: words }).waitFor({
          timeout: STEP_MS,
        })
      }
      assert.deepEqual(errors, [])
    } finally {
      await panel.close()
      await hostWindow.close()
    }
  },
)
