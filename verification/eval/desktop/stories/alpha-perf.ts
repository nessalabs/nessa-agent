import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { chatRow } from "../pages/rows.ts"
import { sendAndExpectReply } from "../pages/workspace.ts"

const SESSION_LIST_ROW = ".workspace-list [data-session-row]"
const SEEDED_COUNT = 8

export default story(
  {
    rule: "ALPHAPERF-001",
    scenario: "desktop-window-interactive-turn-and-list-switch-without-stalls",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const agent = world.agent("codex")
    const windowHandle = await people.owner.window("chromium", { host: "desktop" })
    const { page } = windowHandle

    await page.setViewportSize({ width: 1440, height: 900 })

    const ids: string[] = []
    for (let i = 0; i < SEEDED_COUNT; i += 1) {
      ids.push(randomUUID())
    }
    await Promise.all(
      ids.map(async (conversationId, index) => {
        await client.conversation.create({ conversationId, agent: agent.kind })
        await client.conversation.submit(
          client.conversation.prepare(
            conversationId,
            `alpha perf seeded turn ${index + 1}`,
          ),
        )
      }),
    )
    await waitFor(
      async () => {
        const views = await Promise.all(ids.map((id) => client.conversation.read(id)))
        return views.every(
          (view) =>
            view.messages.length >= 2 && view.messages.at(-1)?.status === "completed",
        )
      },
      (ready) => ready,
      abort,
      "all seeded conversations to complete their initial turns",
    )

    await waitFor(
      () => page.locator(SESSION_LIST_ROW).count(),
      (count) => count >= SEEDED_COUNT,
      abort,
      "seeded rows to appear in window",
    )

    for (let i = 0; i < 4; i += 1) {
      await chatRow(page, ids[i]).first().click()
      await waitFor(
        () => page.getByText(`alpha perf seeded turn ${i + 1}`).count(),
        (count) => count > 0,
        abort,
        `switch to seeded chat ${i + 1}`,
      )
    }

    await sendAndExpectReply(
      page,
      agent,
      "alpha perf interactive prompt",
      "alpha perf interactive reply",
      abort,
    )

    assert.deepEqual(windowHandle.errors(), [])
  },
)
