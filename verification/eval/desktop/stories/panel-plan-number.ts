import assert from "node:assert/strict"
import { sendText } from "../../src/client-steps.ts"
import { gateway, mock, story } from "../../src/index.ts"
import { STEP_MS, seedConversation } from "../../turns/turns.ts"
import { openPanel } from "../panel.ts"

const CARD_WIDTH = 336

const call = (tool: string, args: object) => ({
  do: "tool" as const,
  title: tool,
  call: { server: "nessa-agents", tool, arguments: args },
})
const plan = (last: "in_progress" | "done") =>
  call("update_plan", {
    steps: [
      { text: "Find the latest price report", status: "done" },
      { text: "Work out the yearly change", status: last },
    ],
  })

export default story(
  {
    rule: "CHATVIEW-033",
    scenario: "plan-turns-into-the-number",
    needs: ["world.local", "agent.mock", "world.window.chromium", "world.window.host"],
    world: { gateway: gateway.local(), agents: { kiro: mock.kiro() } },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const kiro = world.agent("kiro")
    const { conversationId } = await seedConversation(
      client,
      (turn) => kiro.queueTurn(turn),
      "kiro",
      "seed panel number chat",
      abort,
    )
    const title = "Panel number chat"
    await client.sessions.rename({ sessionId: conversationId, title })
    const hostWindow = await people.owner.window("chromium", { host: "desktop" })
    const { panel, errors } = await openPanel(hostWindow.page, world.gateway, title)
    const compact = async (state: string) => {
      const card = panel.locator(`[data-plan-state="${state}"]`)
      const { width, spills } = await card.evaluate((node) => ({
        width: node.getBoundingClientRect().width,
        spills: node.scrollWidth - node.clientWidth,
      }))
      assert.ok(width <= CARD_WIDTH, `the ${state} card is ${width} wide`)
      assert.ok(spills <= 0, `the ${state} card's words spill by ${spills}`)
    }
    try {
      await kiro.queueTurn({
        steps: [
          plan("in_progress"),
          { do: "pause", ms: 3_000 },
          call("show_number", {
            value: "3.7%",
            label: "US annual inflation",
            period: "November 2026",
            source: "Bureau of Labor Statistics",
          }),
          plan("done"),
          { do: "text", chunks: ["Petrol and rent moved it."] },
          { do: "end" },
        ],
      })
      await sendText(client, conversationId, "US inflation 2026")
      await panel.locator('[data-plan-state="running"]').waitFor({ timeout: STEP_MS })
      await compact("running")
      const answered = panel.locator('[data-plan-state="answered"]')
      await answered.getByText("3.7%").waitFor({ timeout: STEP_MS })
      await answered
        .getByText("November 2026 · Bureau of Labor Statistics")
        .waitFor({ timeout: STEP_MS })
      assert.equal(await panel.locator("[data-plan]").count(), 1)
      assert.equal(await panel.getByText("3.7%").count(), 1)
      assert.equal(await panel.getByText(/^(Ran|Running)/).count(), 0)
      await answered.getByRole("button", { name: "2 steps" }).click({ timeout: STEP_MS })
      assert.equal(await answered.locator('[data-slot="plan-step"]').count(), 2)
      await compact("answered")
      assert.deepEqual(errors, [])
    } finally {
      await panel.close()
      await hostWindow.close()
    }
  },
)
