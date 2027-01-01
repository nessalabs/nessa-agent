import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { openSettings } from "../../src/window-settings.ts"
import { answerOnCard, asksToRun } from "../command-asks.ts"
import { openChat } from "../pages/chat.ts"
import { replyText, seedConversation, sendFromDock, waitForTurn } from "../turns.ts"

const COMMANDS = ["npm test", "npm run deploy"]

export default story(
  {
    rule: "LASTING-001",
    scenario: "always-and-never-outlive-a-restart-and-end-when-taken-back",
    needs: ["world.local", "agent.mock", "world.window.chromium", "fault.kill"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    let client = await people.owner.app()
    const codex = world.agent("codex")
    const { conversationId } = await seedConversation(
      client,
      (turn) => codex.queueTurn(turn),
      "codex",
      "seed lasting answers",
      abort,
      "ask",
    )
    const { page } = await people.owner.window("chromium")
    const ask = async (
      prompt: string,
      given: readonly Parameters<typeof answerOnCard>[3][],
    ) => {
      const dock = await openChat(page, conversationId)
      await codex.queueTurn({ steps: [...COMMANDS.map(asksToRun), { do: "end" }] })
      const before = await sendFromDock(client, conversationId, dock, prompt)
      for (const answer of given)
        await answerOnCard(client, page, conversationId, answer, abort)
      const { turn } = await waitForTurn(
        client,
        conversationId,
        before,
        prompt,
        abort,
        `"${prompt}" to end`,
      )
      return replyText(turn)
    }

    const said = "Ran npm test. Skipped npm run deploy. "
    const lasting = ["Always allow this command", { more: "Never allow this command" }]
    assert.equal(await ask("first", lasting), said)
    await world.faults.kill("gateway", "SIGKILL")
    await world.faults.restart("gateway")
    client = await people.owner.app()
    await page.reload()
    assert.equal(await ask("second", []), said, "nobody was asked")

    await openSettings(page, abort, "Privacy and permissions")
    for (const rule of ["Always allow “npm test”", "Never allow “npm run deploy”"]) {
      const row = page.locator(".settings-row", { hasText: rule })
      await row.getByRole("button").click()
      await waitFor(
        () => row.count(),
        (count) => count === 0,
        abort,
        `"${rule}" to be taken back`,
      )
    }
    await page.reload()
    assert.equal(
      await ask("third", ["Deny", "Allow once"]),
      "Skipped npm test. Ran npm run deploy. ",
      "both are asked about again",
    )
  },
)
