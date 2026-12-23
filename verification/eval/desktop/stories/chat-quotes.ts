import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { createChatInWindow } from "../pages/workspace.ts"

const FOCUSED = "[data-pane-key][data-pane-focused]"
const REPLY = "The cache lives in the gateway process memory and resets on restart."
const PASSAGE = "The cache lives in the gateway process memory"

export default story(
  {
    rule: "QUOTE-002",
    scenario: "quote-comment-edit-send",
    needs: [
      "world.local",
      "world.window.chromium",
      "world.window.webkit",
      "agent.mock",
      "agent.mock.claude",
    ],
    world: { gateway: gateway.local(), agents: { claude: mock.claude() } },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const agent = world.agent("claude")
    for (const engine of ["chromium", "webkit"] as const) {
      const window = await people.owner.window(engine)
      const page = window.page

      const chatId = await createChatInWindow(
        page,
        client,
        agent,
        "where is the cache?",
        REPLY,
        abort,
      )
      const pane = page.locator(FOCUSED)

      await pane
        .locator('[data-role="agent"] p')
        .filter({ hasText: REPLY })
        .first()
        .evaluate((prose, passage) => {
          const walker = prose.ownerDocument.createTreeWalker(prose, NodeFilter.SHOW_TEXT)
          for (let node = walker.nextNode(); node; node = walker.nextNode()) {
            const at = (node.textContent ?? "").indexOf(passage)
            if (at < 0) continue
            const range = prose.ownerDocument.createRange()
            range.setStart(node, at)
            range.setEnd(node, at + passage.length)
            const selection = prose.ownerDocument.getSelection()
            selection?.removeAllRanges()
            selection?.addRange(range)
            prose.dispatchEvent(new PointerEvent("pointerup", { bubbles: true }))
            return
          }
          throw new Error("passage not in the reply")
        }, PASSAGE)

      const pill = pane.locator("[data-quote-selection]")
      await pill.getByRole("button", { name: "Comment", exact: true }).click()
      const field = pill.getByRole("textbox", { name: "Comment on the selection" })
      await field.fill("Is that safe?")
      await field.press("Enter")

      const chip = pane.locator(".desktop-composer-quote .desktop-quote-chip")
      await waitFor(
        async () => (await chip.count()) === 1 && (await pill.count()) === 0,
        (ready) => ready,
        abort,
        "the quote to land on the composer as one chip and the pill to go",
      )

      await chip.click()
      const card = page.locator("[data-quote-card]")
      const comment = card.getByRole("textbox", { name: "Comment" })
      assert.equal(await comment.inputValue(), "Is that safe?")
      await waitFor(
        () => comment.evaluate((field) => field === field.ownerDocument.activeElement),
        (focused) => focused,
        abort,
        `${engine}: the card's comment field to take focus`,
      )
      const [cardBox, chipBox] = await Promise.all([
        card.boundingBox(),
        chip.boundingBox(),
      ])
      assert.ok(
        cardBox && chipBox && cardBox.y + cardBox.height <= chipBox.y && cardBox.y >= 0,
        `${engine}: the card sits above its chip, inside the window: ${JSON.stringify({ cardBox, chipBox })}`,
      )
      assert.match(
        (await card.locator("blockquote").textContent()) ?? "",
        new RegExp(PASSAGE),
      )
      await comment.fill("Is that safe across restarts?")
      await comment.press("Escape")
      await waitFor(
        () => card.isVisible(),
        (shown) => !shown,
        abort,
        "the quote card to close",
      )
      await waitFor(
        () => chip.textContent(),
        (text) => (text ?? "").includes("Is that safe across restarts?"),
        abort,
        "the chip to show the edited comment",
      )

      const before = new Set(
        (await client.calls.sessions.get({ conversationId: chatId })).messages.map(
          (message) => message.executionId,
        ),
      )
      await agent.queueTurn({
        steps: [{ do: "text", chunks: ["got: ${prompt.text}"] }, { do: "end" }],
      })
      const message = pane.getByRole("textbox", { name: "Message" }).first()
      await message.fill("Please check.")
      await message.press("Enter")

      await waitFor(
        () => chip.count(),
        (count) => count === 0,
        abort,
        "the composer to let the quote go on Send",
      )
      const done = await waitFor(
        () => client.calls.sessions.get({ conversationId: chatId }),
        (view) =>
          view.messages.some(
            (turn) => !before.has(turn.executionId) && turn.status === "completed",
          ),
        abort,
        "the quoted turn to complete",
      )
      const turn = done.messages.find(
        (each) => !before.has(each.executionId) && each.status === "completed",
      )
      assert.ok(turn, "the quoted turn completed")
      const expected = `<chat-quote>\n> ${PASSAGE}\n\nIs that safe across restarts?\n</chat-quote>\n\nPlease check.`
      assert.equal(
        turn.userText,
        expected,
        "the agent receives the quote, its comment, then the words",
      )
      const echoed = (turn.parts ?? [])
        .map((part) => part.text ?? "")
        .join("")
        .trim()
      assert.equal(
        echoed,
        `got: ${expected}`,
        "the agent's own prompt holds the passage, the edited comment, then the words",
      )

      const bubble = pane
        .locator('.workspace-message[data-role="user"]')
        .filter({ hasText: "Please check." })
      await waitFor(
        async () =>
          (await bubble.locator(".desktop-sent-quotes .desktop-quote-chip").count()) ===
            1 && !((await bubble.textContent()) ?? "").includes("<chat-quote>"),
        (shown) => shown,
        abort,
        "the sent bubble to show the quote as a chip, never the raw block",
      )
      assert.deepEqual(window.errors(), [], `${engine} window errors`)
    }
  },
)
