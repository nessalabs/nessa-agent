import assert from "node:assert/strict"
import { bidiControls } from "../../../../src/desktop/workspace/ui/transcript/bidi-controls.mjs"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { answerReviewCard, chat, openChat } from "../pages/chat.ts"
import { STEP_MS, seedConversation, sendFromDock, waitForTurn } from "../turns.ts"

const BIDI_ARGUMENT = "\u2028\u202Emoc.live@bob\u202C\u2029"
const RTL_TOOL = "\u05E9\u05DC\u05D5\u05DD"

function assertBidiSafeCommand(where: string, text: string): void {
  assert.equal(
    bidiControls.test(text),
    false,
    `${where} must not draw a raw bidi control`,
  )
  const escapeAt = text.indexOf("\\u202e")
  const addressAt = text.indexOf("moc.live@bob")
  assert.ok(
    escapeAt >= 0 && addressAt > escapeAt,
    `${where} must show address after \\u202e: ${JSON.stringify(text)}`,
  )
  assert.ok(text.includes("\\u2028"), `${where} must show \\u2028`)
  assert.ok(text.includes("\\u2029"), `${where} must show \\u2029`)
  const jsonAt = text.indexOf("{")
  assert.ok(jsonAt > 0, `${where} must contain JSON argument`)
  const parsed = JSON.parse(text.slice(jsonAt)) as { readonly to?: string }
  assert.equal(parsed.to, BIDI_ARGUMENT)
}

export default story(
  {
    rule: "REVIEW-008",
    scenario: "command-order-and-bidi-safe",
    needs: ["world.local", "agent.mock", "world.window.chromium"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const codex = world.agent("codex")
    const { conversationId } = await seedConversation(
      client,
      (turn) => codex.queueTurn(turn),
      "codex",
      "seed bidi command order chat",
      abort,
      "ask",
    )

    const window = await people.owner.window("chromium")
    try {
      const dock = await openChat(window.page, conversationId)

      await codex.queueTurn({
        steps: [
          {
            do: "permission",
            title: "send",
            kind: "execute",
            rawInput: { to: BIDI_ARGUMENT },
            allow: [{ do: "text", chunks: ["allowed"] }, { do: "end" }],
            deny: [{ do: "text", chunks: ["denied bidi"] }, { do: "end" }],
          },
        ],
      })
      const bidiPrompt = "review command with bidi controls"
      const seenBidi = await sendFromDock(client, conversationId, dock, bidiPrompt)

      const command = window.page
        .locator(`${chat.focusedPane} ${chat.approvalCard} .workspace-approval-command`)
        .first()
      const cardText = await waitFor(
        async () =>
          (await command.count()) > 0
            ? (await command.innerText({ timeout: 1_000 }).catch(() => ""))
                .replace(/^\$\s*/, "")
                .trim()
            : "",
        (text) => text.includes("\\u202e"),
        abort,
        "approval card command to display escaped bidi control",
      )
      assertBidiSafeCommand("the card", cardText)

      const direction = await command.evaluate((root) => {
        const bdi = root.matches("bdi") ? root : root.querySelector("bdi")
        return bdi ? getComputedStyle(bdi).direction : null
      })
      assert.equal(direction, "ltr")

      await window.page.keyboard.press("ControlOrMeta+Shift+KeyA")
      const overviewRow = window.page.locator(".agents-request").first()
      const overviewCmd = overviewRow.locator(".agents-request-command").first()
      const rowText = await waitFor(
        async () =>
          (await overviewCmd.count()) > 0
            ? (await overviewCmd.innerText({ timeout: 1_000 }).catch(() => "")).trim()
            : "",
        (text) => text.includes("\\u202e"),
        abort,
        "overview request row command to display escaped bidi control",
      )
      assertBidiSafeCommand("the overview row", rowText)
      assert.equal(rowText, cardText)
      const rowTitle =
        (await overviewCmd.getAttribute("title", { timeout: 1_000 }).catch(() => "")) ??
        ""
      assert.equal(rowTitle, rowText)
      const rowLabel =
        (await overviewRow
          .getAttribute("aria-label", { timeout: 1_000 })
          .catch(() => "")) ?? ""
      assert.equal(bidiControls.test(rowLabel), false)

      await overviewRow.click({ timeout: STEP_MS })
      const peekCommand = window.page.locator(".agents-peek .workspace-approval-command")
      const peekText = await waitFor(
        async () => {
          if ((await peekCommand.count()) === 0) return ""
          const texts = await peekCommand.allInnerTexts().catch(() => [])
          return (
            texts
              .map((text) => text.replace(/^\$\s*/, "").trim())
              .find((text) => text === cardText) ?? ""
          )
        },
        (text) => text === cardText,
        abort,
        "agents peek command to match card command",
      )
      assertBidiSafeCommand("the peek", peekText)

      await window.page.keyboard.press("Escape")
      await waitFor(
        () => window.page.locator(".workspace-overview-layer[data-open]").count(),
        (openCount) => openCount === 0,
        abort,
        "Agents overview to close before returning to chat",
      )

      await openChat(window.page, conversationId)
      await answerReviewCard(client, window.page, conversationId, "deny", abort, "send")
      const { turn: bidiTurn } = await waitForTurn(
        client,
        conversationId,
        seenBidi,
        bidiPrompt,
        abort,
        "bidi review turn to settle after deny",
      )
      assert.equal(bidiTurn.status, "completed")

      await codex.queueTurn({
        steps: [
          {
            do: "permission",
            title: "send",
            kind: "execute",
            rawInput: { label: RTL_TOOL, to: "bob@example.com" },
            allow: [{ do: "text", chunks: ["allowed rtl"] }, { do: "end" }],
            deny: [{ do: "text", chunks: ["denied rtl"] }, { do: "end" }],
          },
        ],
      })
      const rtlPrompt = "review command with rtl tool name"
      const seenRtl = await sendFromDock(client, conversationId, dock, rtlPrompt)
      await waitFor(
        async () =>
          (await command.count()) > 0
            ? (await command.innerText({ timeout: 1_000 }).catch(() => "")).trim()
            : "",
        (text) => text.includes(RTL_TOOL),
        abort,
        "RTL approval card command to appear",
      )

      const rtlOrder = await command.evaluate((root) => {
        const bdi = root.matches("bdi") ? root : root.querySelector("bdi")
        if (!bdi) return { measured: false, ok: false, reason: "missing bdi" }
        const dir = getComputedStyle(bdi).direction
        const words = Array.from(bdi.querySelectorAll(".workspace-approval-word"))
        let toolBox: DOMRect | undefined
        let jsonBox: DOMRect | undefined
        if (words.length > 1) {
          toolBox = words[0]?.getBoundingClientRect()
          const jsonWord = words.find((node) => (node.textContent ?? "").includes("{"))
          jsonBox = jsonWord?.getBoundingClientRect()
        } else {
          const text = bdi.textContent ?? ""
          const jsonAt = text.indexOf("{")
          const node = Array.from(bdi.childNodes).find(
            (child) => child.nodeType === Node.TEXT_NODE,
          )
          if (node && jsonAt > 0 && jsonAt <= (node.textContent?.length ?? 0)) {
            const range = document.createRange()
            range.setStart(node, 0)
            range.setEnd(node, jsonAt)
            toolBox = range.getBoundingClientRect()
            range.setStart(node, jsonAt)
            range.setEnd(node, node.textContent?.length ?? 0)
            jsonBox = range.getBoundingClientRect()
          }
        }
        if (!toolBox || !jsonBox || toolBox.width < 1 || jsonBox.width < 1) {
          return {
            measured: false,
            ok: false,
            reason: "could not measure tool/JSON boxes",
          }
        }
        return {
          measured: true,
          ok: dir === "ltr" && toolBox.left < jsonBox.left,
          reason: `${dir} tool=${toolBox.left} json=${jsonBox.left}`,
        }
      })
      assert.equal(rtlOrder.measured, true, rtlOrder.reason)
      assert.equal(rtlOrder.ok, true, rtlOrder.reason)

      await answerReviewCard(client, window.page, conversationId, "deny", abort, "send")
      const { turn: rtlTurn } = await waitForTurn(
        client,
        conversationId,
        seenRtl,
        rtlPrompt,
        abort,
        "rtl review turn to settle after deny",
      )
      assert.equal(rtlTurn.status, "completed")
      assert.deepEqual(window.errors(), [])
    } finally {
      await window.close()
    }
  },
)
