import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { openArtifactInWindow, openChat, runTurn } from "../artifacts.ts"
import { end, publish, say, writeFile } from "../steps/artifacts.ts"

const SENT = "is the doc empty?"
const ANSWER = "The doc holds four sections."

export default story(
  {
    rule: "TRANSCRIPT-002",
    scenario: "send-beside-an-open-document",
    needs: [
      "world.local",
      "world.window.chromium",
      "world.window.webkit",
      "agent.mock",
      "artifact.window",
    ],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const owner = await people.owner.app()
    const agent = world.agent("codex")
    const chat = await openChat(owner)
    for (const turn of [1, 2, 3]) {
      await runTurn(
        owner,
        agent,
        chat,
        `turn ${turn}: tell me about lupins in a few sentences`,
        turn === 3
          ? [
              writeFile("outputs/lupin.md", "# Lupin\n\nA flower.\n"),
              publish("outputs/lupin.md"),
            ]
          : [],
        `Turn ${turn}. Lupins are flowering plants in the pea family, grown for their tall spikes of blooms, their seeds, and the nitrogen they leave in the soil.`,
        abort,
      )
    }

    for (const engine of ["chromium", "webkit"] as const) {
      const window = await people.owner.window(engine)
      const page = window.page
      await openArtifactInWindow(page, chat, "lupin.md", abort)
      await page.locator("[data-artifact-view]").getByText("A flower.").waitFor()
      const beside = page.locator('[data-slot="focus-view-side-chat"]')
      await beside.locator("[data-chat-views-side]").waitFor()

      await agent.queueTurn({ steps: [say(`${ANSWER} (${engine})`), end] })
      const field = beside.getByRole("textbox").last()
      await field.fill(`${SENT} (${engine})`)
      await page.keyboard.press("Enter")

      await waitFor(
        () => beside.getByText(`${ANSWER} (${engine})`).count(),
        (count) => count > 0,
        abort,
        `${engine}: the answer to show in the chat beside the document`,
      )
      const turns = (await owner.calls.sessions.get({ conversationId: chat })).messages
      assert.equal(
        turns.at(-1)?.userText,
        `${SENT} (${engine})`,
        `${engine}: the gateway took the message sent beside the document`,
      )
      assert.deepEqual(window.errors(), [], `${engine}: the window logged no errors`)
    }
  },
)
