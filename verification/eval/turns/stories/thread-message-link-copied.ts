import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { newChat, sendText } from "../../src/client-steps.ts"
import { openChat } from "../pages/chat.ts"
import { STEP_MS, waitForTurn } from "../turns.ts"

export default story(
  {
    rule: "THREAD-020",
    scenario: "message-link-copied-in-window",
    needs: ["world.local", "agent.mock", "world.window.chromium", "world.window.webkit"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const { sessionId } = await newChat(client, { agent: "codex" })
    await world.agent("codex").queueTurn({
      steps: [{ do: "text", chunks: ["We keep the zebra stripes."] }, { do: "end" }],
    })
    const prompt = "stripes or dots"
    await sendText(client, sessionId, prompt)
    const { turn } = await waitForTurn(
      client,
      sessionId,
      new Set(),
      prompt,
      abort,
      "the turn to link",
    )
    const address = `nessa://session/${sessionId}/turn/${turn.turnId}`

    for (const engine of ["chromium", "webkit"] as const) {
      const window = await people.owner.window(engine)
      const { page } = window
      await page.evaluate(() => {
        const copied: string[] = []
        Object.assign(globalThis, { copied })
        Object.defineProperty(navigator, "clipboard", {
          configurable: true,
          value: { writeText: async (text: string) => void copied.push(text) },
        })
      })
      await openChat(page, sessionId)
      for (const role of ["user", "agent"]) {
        const message = page.locator(`.workspace-message[data-role="${role}"]`).last()
        await message.hover({ timeout: STEP_MS })
        const link = message.locator(".workspace-message-link")
        await waitFor(
          () => link.evaluate((shown) => getComputedStyle(shown).opacity),
          (opacity) => opacity === "1",
          abort,
          `pointing at the ${role}'s message to show its copy icon`,
        )
        await link.locator("[data-copy-message-link]").click({ timeout: STEP_MS })
      }
      const copied = await waitFor(
        () => page.evaluate(() => (globalThis as unknown as { copied: string[] }).copied),
        (texts) => texts.length === 2,
        abort,
        "both links to reach the clipboard",
      )
      assert.deepEqual(copied, [address, `${address}/reply`])
      assert.deepEqual(window.errors(), [])
      await window.close()
    }
  },
)
