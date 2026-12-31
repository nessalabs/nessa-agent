import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { cardOf } from "../../desktop/chat-cards.ts"
import { chat, openChat } from "../pages/chat.ts"
import { STEP_MS, replyText, waitForTurn } from "../turns.ts"
import { newChat, sendText } from "../../src/client-steps.ts"

export default story(
  {
    rule: "THREAD-016",
    scenario: "own-words-open-the-chat",
    needs: ["world.local", "agent.mock", "world.window.chromium", "world.window.webkit"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const { sessionId: parentId } = await newChat(client, {
      agent: "codex",
    })
    await world.agent("codex").queueTurn({
      steps: [{ do: "text", chunks: ["seed reply"] }, { do: "end" }],
    })
    const seedPrompt = "seed"
    await sendText(client, parentId, seedPrompt)
    await waitForTurn(client, parentId, new Set(), seedPrompt, abort, "the seed turn")
    await world.agent("codex").queueTurn({
      steps: [
        {
          do: "tool",
          title: "create_thread",
          call: {
            server: "nessa-agents",
            tool: "create_thread",
            arguments: { message: "child task" },
          },
          save: "thread",
        },
        {
          do: "text",
          chunks: ["Started ", "[the **child** work](", "${thread.link})", " to do it."],
        },
        { do: "end" },
      ],
    })
    const prompt = "start a thread"
    await sendText(client, parentId, prompt)
    const turn = await waitForTurn(
      client,
      parentId,
      new Set(),
      prompt,
      abort,
      "the turn to end",
    )
    assert.equal(turn.turn.status, "completed")
    const childId = /\]\(nessa:\/\/session\/([0-9a-f-]{36})\)/.exec(
      replyText(turn.turn),
    )?.[1]
    assert.ok(childId, "the reply did not link the new thread")

    for (const engine of ["chromium", "webkit"] as const) {
      const window = await people.owner.window(engine)
      const { page } = window
      await openChat(page, parentId)
      const link = page.locator(
        `.workspace-message[data-role="agent"] ${chat.chatLink(childId)}`,
      )
      await link.waitFor({ state: "visible", timeout: STEP_MS })
      assert.equal((await link.innerText()).trim(), "the child work")
      assert.equal(await link.locator("strong").innerText(), "child")
      const shown = await page.locator(chat.row(childId)).first().innerText()
      await link.hover()
      const card = cardOf(page)
      await card.waitFor({ state: "visible", timeout: STEP_MS })
      const named = (await card.getAttribute("aria-label"))?.replace(/^About /, "")
      assert.ok(
        named && shown.includes(named),
        `${named} is not the chat's title: ${shown}`,
      )

      await link.click({ timeout: STEP_MS })
      await waitFor(
        async () =>
          (await page.locator(`${chat.row(childId)}[aria-selected="true"]`).count()) > 0,
        (selected) => selected,
        abort,
        "pressing the linked words to bring the new thread to the front",
      )
      assert.deepEqual(window.errors(), [])
      await window.close()
    }
  },
)
