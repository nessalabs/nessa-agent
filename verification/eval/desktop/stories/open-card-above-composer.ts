import assert from "node:assert/strict"
import { sendText } from "../../src/client-steps.ts"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { openChat } from "../../turns/pages/chat.ts"
import { replyText, STEP_MS, seedConversation, waitForTurn } from "../../turns/turns.ts"
import { openPanel } from "../panel.ts"

const PILL = "[data-pill]"
const OPEN_IN_CHAT = ".nessa-transcript-region [data-view-state='open']"
const ROOM = ".open-cards-room[data-open]"

export default story(
  {
    rule: "CHATVIEW-030",
    scenario: "act-on-a-card-out-of-view",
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
      "seed open card chat",
      abort,
    )
    const title = "Open card chat"
    await client.sessions.rename({ sessionId: conversationId, title })
    const hostWindow = await people.owner.window("chromium", { host: "desktop" })
    await openChat(hostWindow.page, conversationId)
    const { panel, errors } = await openPanel(hostWindow.page, world.gateway, title)
    const pills = (count: number) =>
      waitFor(
        () => panel.locator(PILL).count(),
        (found) => found === count,
        abort,
        `${count} pills above the message box`,
      )
    const turnsNow = async () =>
      new Set(
        (await client.sessions.get({ sessionId: conversationId })).messages.map(
          (each) => each.turnId,
        ),
      )

    const openInChat = (to: string) => panel.locator(OPEN_IN_CHAT).filter({ hasText: to })
    const showMessage = async (to: string, text: string) => {
      await kiro.queueTurn({
        steps: [
          {
            do: "tool" as const,
            title: "Show a view",
            call: {
              server: "nessa-agents",
              tool: "show_view",
              arguments: {
                kind: "message",
                message: { to, text },
                fallback: `A message to ${to} is ready.`,
              },
            },
          },
          { do: "text", chunks: ["Press Send when it is right."] },
          { do: "end" },
        ],
      })
      await sendText(client, conversationId, `write to ${to}`)
      await openInChat(to).waitFor({ timeout: STEP_MS })
    }
    const scrollAway = async (about: string) => {
      await kiro.queueTurn({
        steps: [
          { do: "text", chunks: [`A long story about ${about}.\n\n`.repeat(60)] },
          { do: "end" },
        ],
      })
      await sendText(client, conversationId, `tell me about ${about}`)
      await panel.getByText(`A long story about ${about}.`).last().waitFor({
        timeout: STEP_MS,
      })
      await panel
        .locator("[data-slot='message-scroller-viewport']")
        .evaluate((chat) => chat.scrollTo({ top: chat.scrollHeight }))
    }

    try {
      await showMessage("Mia", "Running ten minutes late")
      await pills(0)
      await scrollAway("trains")
      await pills(1)

      await kiro.queueTurn({
        steps: [{ do: "text", chunks: ["Heard: ${prompt.text}"] }, { do: "end" }],
      })
      const before = await turnsNow()
      await panel.locator(PILL).click({ timeout: STEP_MS })
      const words = panel.locator(ROOM).getByRole("textbox")
      const written = await words.inputValue()
      await words.fill("late ".repeat(2_000))
      await panel
        .locator(ROOM)
        .getByText("This message is too long to send")
        .waitFor({ timeout: STEP_MS })
      await words.fill(written)
      await panel
        .locator(ROOM)
        .getByRole("button", { name: "Send", exact: true })
        .click({ timeout: STEP_MS })
      const sent = await waitForTurn(
        client,
        conversationId,
        before,
        "Send it.",
        abort,
        "the turn that Send starts from above the message box",
      )
      assert.equal(sent.turn.press?.action, "send")
      assert.match(replyText(sent.turn), /Send it\./)
      await pills(0)
      await waitFor(
        () => panel.locator(ROOM).count(),
        (open) => open === 0,
        abort,
        "the sent card to leave",
      )
      assert.equal(await panel.locator(PILL).count(), 0)

      await showMessage("Sam", "See you at six")
      await scrollAway("boats")
      await pills(1)
      await panel.getByRole("button", { name: "Hide Sam" }).click({ timeout: STEP_MS })
      await pills(0)
      assert.equal(await openInChat("Sam").count(), 1)
      assert.deepEqual(errors, [])
    } finally {
      await hostWindow.close()
    }
  },
)
