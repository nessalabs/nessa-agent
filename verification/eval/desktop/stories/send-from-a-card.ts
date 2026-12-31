import assert from "node:assert/strict"
import { sendText } from "../../src/client-steps.ts"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { openChat } from "../../turns/pages/chat.ts"
import { STEP_MS, seedConversation, waitForTurn } from "../../turns/turns.ts"
import { openPanel } from "../panel.ts"
import { madeUpMac } from "../text-messages.ts"

const MIA = { first: "Mia", last: "Chen", number: "+16045550142" }
const WORDS = "Ten minutes late, sorry!"

const card = {
  do: "tool" as const,
  title: "Show a view",
  call: {
    server: "nessa-agents",
    tool: "show_view",
    arguments: {
      kind: "message",
      message: { to: "Mia", address: MIA.number, text: "Running late!" },
      actions: [
        { id: "send", label: "Send", answer: "Sent.", sends: true },
        { id: "drop", label: "Don’t send", answer: "Don’t send it." },
      ],
      fallback: "A message to Mia is ready.",
    },
  },
}

export default story(
  {
    rule: "CHATVIEW-045",
    scenario: "send-from-a-card",
    needs: ["world.local", "agent.mock", "world.window.chromium", "world.window.host"],
    world: { gateway: gateway.local(), agents: { kiro: mock.kiro() } },
  },
  async ({ world, people, abort }) => {
    const mac = madeUpMac(MIA, [
      { id: "asks", text: "Where are you?", at: new Date("2026-12-30T17:00:00Z") },
    ])
    try {
      await world.server.restart({ env: mac.env })
      const client = await people.owner.app()
      const kiro = world.agent("kiro")
      const { conversationId } = await seedConversation(
        client,
        (turn) => kiro.queueTurn(turn),
        "kiro",
        "seed send chat",
        abort,
      )
      const title = "Send chat"
      await client.sessions.rename({ sessionId: conversationId, title })
      const hostWindow = await people.owner.window("chromium", { host: "desktop" })
      await openChat(hostWindow.page, conversationId)
      const { panel, errors } = await openPanel(hostWindow.page, world.gateway, title)
      const turns = async () =>
        (await client.sessions.get({ sessionId: conversationId })).messages
      try {
        const known = new Set((await turns()).map(({ turnId }) => turnId))
        await kiro.queueTurn({ steps: [card, { do: "end" }] })
        const asked = "tell Mia I am late"
        await sendText(client, conversationId, asked)
        await waitForTurn(client, conversationId, known, asked, abort, "the card")

        const shown = panel.locator("[data-view]").last()
        const words = shown.getByRole("textbox")
        await words.fill(WORDS, { timeout: STEP_MS })
        const send = shown.getByRole("button", { name: "Send", exact: true })
        const before = (await turns()).length
        await send.click({ timeout: STEP_MS })
        await shown
          .getByText(/^Not sent\. Allow Automation in System Settings/)
          .waitFor({ timeout: STEP_MS })
        assert.equal(await words.inputValue(), WORDS)
        assert.deepEqual(mac.sent(), [])
        assert.equal((await turns()).length, before)

        mac.allowSending()
        await kiro.queueTurn({ steps: [{ do: "end" }] })
        await send.click({ timeout: STEP_MS })
        await shown.getByText("Sent", { exact: true }).waitFor({ timeout: STEP_MS })
        await shown.getByText(WORDS, { exact: true }).waitFor({ timeout: STEP_MS })
        await waitFor(
          async () => (await turns()).length,
          (count) => count > before,
          abort,
          "the agent to hear that it was sent",
        )
        assert.deepEqual(mac.sent(), [`${mac.talkId}\t${WORDS}`])
        assert.deepEqual(errors, [])
      } finally {
        await panel.close()
        await hostWindow.close()
      }
    } finally {
      mac.remove()
    }
  },
)
