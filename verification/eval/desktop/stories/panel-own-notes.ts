import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { STEP_MS, seedConversation } from "../../turns/turns.ts"
import { openPanel } from "../panel.ts"

export default story(
  {
    rule: "PANELSEND-005",
    scenario: "panel-hides-own-notes",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { claude: mock.claude() } },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const claude = world.agent("claude")
    const { conversationId } = await seedConversation(
      client,
      (turn) => claude.queueTurn(turn),
      "claude",
      "seed panel own notes chat",
      abort,
    )
    const title = "Panel own notes chat"
    await client.sessions.rename({ sessionId: conversationId, title })
    const window = await people.owner.window("chromium", { host: "desktop" })
    const { panel, errors, type } = await openPanel(window.page, world.gateway, title)
    try {
      await claude.queueTurn({
        steps: [
          {
            do: "tool",
            title: "Start background task",
            call: {
              server: "nessa-background",
              tool: "start",
              arguments: {
                taskId: "${prompt.id}",
                command: "sleep 6; printf done",
                timeoutSeconds: 30,
              },
            },
            save: "background",
          },
          { do: "text", chunks: ["Started it."] },
          { do: "end" },
        ],
      })
      await type("run that in the background", "Enter")
      await panel.getByText("Started it.").first().waitFor({ timeout: STEP_MS })

      await claude.queueTurn({
        steps: [{ do: "text", chunks: ["Looking."] }, { do: "wait-cancel" }],
      })
      await type("and look at this meanwhile", "Enter")
      await panel.getByText("Looking.").first().waitFor({ timeout: STEP_MS })

      const pending = async () =>
        (await client.sessions.get({ sessionId: conversationId })).pending
      const [note] = await waitFor(
        pending,
        (waiting) => waiting.length === 1,
        abort,
        "Nessa's own note about the task to wait behind the answer",
      )
      assert.equal(note?.text, "", "the note is sent with nothing in it")

      const joined = "keep it short"
      await type(joined, "Enter")
      await panel.getByText(`Steered: ${joined}`).first().waitFor({ timeout: STEP_MS })
      assert.equal((await pending()).length, 1, "the note still waits")
      assert.equal(
        await panel.locator('[data-slot="composer-queue-badge"]').count(),
        0,
        "nothing says a message is queued",
      )
      assert.deepEqual(errors, [])
    } finally {
      await panel.close()
    }
  },
)
