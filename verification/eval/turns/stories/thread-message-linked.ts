import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { newChat, sendText } from "../../src/client-steps.ts"
import { chat, openChat } from "../pages/chat.ts"
import { STEP_MS, waitForTurn } from "../turns.ts"

const DECISION = "We keep the zebra stripes."
const filler = "A long line about something else entirely. ".repeat(40)

export default story(
  {
    rule: "THREAD-018",
    scenario: "message-opens-in-window",
    needs: ["world.local", "agent.mock", "world.window.chromium", "world.window.webkit"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const { sessionId } = await newChat(client, { agent: "codex" })
    const say = async (prompt: string, text: string) => {
      await world
        .agent("codex")
        .queueTurn({ steps: [{ do: "text", chunks: [text] }, { do: "end" }] })
      await sendText(client, sessionId, prompt)
      await waitForTurn(client, sessionId, new Set(), prompt, abort, prompt)
    }
    await say("stripes or dots", DECISION)
    for (const at of [1, 2, 3, 4]) await say(`filler ${at}`, filler)
    await world.agent("codex").queueTurn({
      steps: [
        {
          do: "tool",
          title: "search_transcript",
          call: {
            server: "nessa-agents",
            tool: "search_transcript",
            arguments: { query: "zebra", before: 5 },
          },
          save: "found",
        },
        {
          do: "text",
          chunks: ["That was [what we decided](", "${found.items.0.link})", "."],
        },
        { do: "end" },
      ],
    })
    const prompt = "what did we decide"
    await sendText(client, sessionId, prompt)
    const { turn } = await waitForTurn(
      client,
      sessionId,
      new Set(),
      prompt,
      abort,
      "the turn that links the decision",
    )
    assert.equal(turn.status, "completed")

    for (const engine of ["chromium", "webkit"] as const) {
      const window = await people.owner.window(engine)
      const { page } = window
      await openChat(page, sessionId)
      const link = page.locator(chat.chatLink(sessionId))
      await link.waitFor({ state: "visible", timeout: STEP_MS })
      assert.equal((await link.innerText()).trim(), "what we decided")
      const decision = page.locator('.workspace-message[data-role="agent"]', {
        hasText: DECISION,
      })
      const inView = () =>
        decision.evaluateAll((found) =>
          found.some((message) => {
            const view = message.closest(".workspace-transcript")?.getBoundingClientRect()
            const box = message.getBoundingClientRect()
            return view !== undefined && box.top >= view.top && box.bottom <= view.bottom
          }),
        )
      assert.equal(await inView(), false, "the decision was in view before the press")

      await link.click({ timeout: STEP_MS })
      await waitFor(
        inView,
        (shown) => shown,
        abort,
        "pressing the linked words to bring the decision into view",
      )
      assert.equal(await page.locator("[data-linked-message]").count(), 0)
      assert.deepEqual(window.errors(), [])
      await window.close()
    }
  },
)
