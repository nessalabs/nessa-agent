import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { chat, openChat } from "../pages/chat.ts"
import {
  STEP_MS,
  replyText,
  seedConversation,
  sendFromDock,
  waitForTurn,
} from "../turns.ts"

const ACTIONS = [
  { id: "send", label: "Send", answer: "Send it." },
  { id: "shorter", label: "Shorter", answer: "Make it shorter." },
]
const draft = (text: string) => ({
  kind: "message",
  message: { to: "Mia", text },
  actions: ACTIONS,
  fallback: "A message to Mia is ready.",
})
const call = (args: Record<string, unknown>) => ({
  do: "tool" as const,
  title: "Show a view",
  call: { server: "nessa-agents", tool: "show_view", arguments: args },
  save: "shown",
})

export default story(
  {
    rule: "CHATVIEW-008",
    scenario: "press-goes-to-the-agent",
    needs: ["world.local", "agent.mock", "agent.mock.kiro", "world.window.chromium"],
    world: { gateway: gateway.local(), agents: { kiro: mock.kiro() } },
  },
  async ({ world, people, abort }) => {
    let client = await people.owner.app()
    const kiro = world.agent("kiro")
    const { conversationId } = await seedConversation(
      client,
      (turn) => kiro.queueTurn(turn),
      "kiro",
      "seed message chat",
      abort,
    )
    const window = await people.owner.window("chromium")
    try {
      const dock = await openChat(window.page, conversationId)
      await kiro.queueTurn({
        steps: [
          call(draft("Running about ten minutes late, sorry!")),
          { do: "text", chunks: ["Ready when you are."] },
          { do: "end" },
        ],
      })
      const prompt = "tell Mia I am late"
      const seen = await sendFromDock(client, conversationId, dock, prompt)
      const first = await waitForTurn(
        client,
        conversationId,
        seen,
        prompt,
        abort,
        "the turn that shows the message",
      )
      const [shown] = first.turn.views ?? []
      assert.ok(shown, "the turn carries its view")
      assert.deepEqual([shown.version, shown.state], ["1.0", "open"])

      const card = window.page
        .locator(chat.focusedPane)
        .locator(`[data-view="${shown.viewId}"]`)
      const stands = (state: string) =>
        waitFor(
          () => card.getAttribute("data-view-state", { timeout: STEP_MS }),
          (current) => current === state,
          abort,
          `the card to be ${state}`,
        )
      const turnsNow = async () =>
        new Set(
          (await client.sessions.get({ sessionId: conversationId })).messages.map(
            (each) => each.turnId,
          ),
        )
      const button = (label: string) =>
        card.getByRole("button", { name: label, exact: true })

      await stands("open")
      await kiro.queueTurn({
        steps: [
          call({ ...draft("Ten late, sorry!"), viewId: shown.viewId, ifRevision: 1 }),
          { do: "text", chunks: ["Heard: ${prompt.text}"] },
          { do: "end" },
        ],
      })
      const beforeShorter = await turnsNow()
      await button("Shorter").click({ timeout: STEP_MS })
      const shorter = await waitForTurn(
        client,
        conversationId,
        beforeShorter,
        "Make it shorter.",
        abort,
        "the turn that Shorter starts",
      )
      assert.deepEqual(shorter.turn.press, {
        viewId: shown.viewId,
        version: "1.0",
        action: "shorter",
      })
      const heard = replyText(shorter.turn)
      assert.ok(heard.includes("Make it shorter."), heard)
      assert.ok(heard.includes(shown.viewId), heard)
      await waitFor(
        () => card.getByRole("textbox").inputValue({ timeout: STEP_MS }),
        (text) => text === "Ten late, sorry!",
        abort,
        "the card to show the shorter message",
      )

      await kiro.queueTurn({
        steps: [
          call({ viewId: shown.viewId, ifRevision: 2, end: true }),
          { do: "text", chunks: ["Sent to Mia."] },
          { do: "end" },
        ],
      })
      const beforeSend = await turnsNow()
      const again = window.page
        .locator(chat.focusedPane)
        .getByRole("button", { name: "Send again", exact: true })
      await world.server.restart({
        whileStopped: async () => {
          await button("Send").click({ timeout: STEP_MS })
          await again.waitFor({ timeout: STEP_MS })
          await stands("open")
        },
      })
      client = await people.owner.app()
      await waitFor(
        async () => {
          if (await again.isVisible()) await again.click({ timeout: STEP_MS })
          return (await turnsNow()).size > beforeSend.size
        },
        (arrived) => arrived,
        abort,
        "the press to arrive once the gateway is back",
      )
      const sent = await waitForTurn(
        client,
        conversationId,
        beforeSend,
        "Send it.",
        abort,
        "the turn that Send starts",
      )
      assert.equal(sent.turn.press?.version, "2.0")
      assert.match(replyText(sent.turn), /Sent to Mia\./)
      await stands("ended")
      assert.equal(await card.getByRole("button").count(), 0)
      assert.deepEqual(
        sent.view.messages.flatMap((each) => (each.press ? [each.press.action] : [])),
        ["shorter", "send"],
      )
      assert.deepEqual(
        window.errors().filter((error) => !error.includes("ERR_CONNECTION_REFUSED")),
        [],
      )
    } finally {
      await window.close()
    }
  },
)
