import assert from "node:assert/strict"
import type { Page } from "playwright"
import { sendText } from "../../src/client-steps.ts"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { openChat } from "../../turns/pages/chat.ts"
import { STEP_MS, seedConversation, waitForTurn } from "../../turns/turns.ts"
import { openPanel } from "../panel.ts"
import { madeUpMac } from "../text-messages.ts"

const picture = Buffer.from(
  "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==",
  "base64",
)
const MIA = { first: "Mia", last: "Chen", number: "+16045550142", picture }

const message = (to: string, address: string) => ({
  do: "tool" as const,
  title: "Show a view",
  call: {
    server: "nessa-agents",
    tool: "show_view",
    arguments: {
      kind: "message",
      message: { to, address, text: "Running late!" },
      actions: [{ id: "send", label: "Send", answer: "Send it." }],
      fallback: `A message to ${to} is ready.`,
    },
  },
})

export default story(
  {
    rule: "CHATVIEW-043",
    scenario: "person-on-a-message-card",
    needs: [
      "world.local",
      "agent.mock",
      "world.window.chromium",
      "world.window.webkit",
      "world.window.host",
    ],
    world: { gateway: gateway.local(), agents: { kiro: mock.kiro() } },
  },
  async ({ world, people, abort }) => {
    const mac = madeUpMac(MIA, [])
    try {
      await world.server.restart({ env: mac.env })
      const client = await people.owner.app()
      const kiro = world.agent("kiro")
      const { conversationId } = await seedConversation(
        client,
        (turn) => kiro.queueTurn(turn),
        "kiro",
        "seed message card chat",
        abort,
      )
      const title = "Message card chat"
      await client.sessions.rename({ sessionId: conversationId, title })
      const hostWindow = await people.owner.window("chromium", { host: "desktop" })
      const window = hostWindow.page
      await openChat(window, conversationId)
      const otherWindow = await people.owner.window("webkit", { host: "desktop" })
      const other = otherWindow.page
      await openChat(other, conversationId)
      const { panel, errors } = await openPanel(window, world.gateway, title)
      try {
        const ask = async (text: string, to: string, address: string) => {
          const { messages } = await client.sessions.get({ sessionId: conversationId })
          const known = new Set(messages.map(({ turnId }) => turnId))
          await kiro.queueTurn({ steps: [message(to, address), { do: "end" }] })
          await sendText(client, conversationId, text)
          await waitForTurn(client, conversationId, known, text, abort, `“${text}”`)
        }
        const card = (page: Page) => page.locator("[data-view]").last()
        const reads = (page: Page, line: string) =>
          card(page).getByText(line, { exact: true }).waitFor({ timeout: STEP_MS })

        await ask("tell my friend I am late", "M.", MIA.number)
        for (const page of [panel, window, other]) {
          await reads(page, "Mia Chen")
          await reads(page, "+1 (604) 555-0142")
          await waitFor(
            () =>
              card(page)
                .locator("img")
                .evaluate((image: HTMLImageElement) => image.naturalWidth),
            (width) => width > 0,
            abort,
            "Mia's picture to be drawn",
          )
        }

        await ask("tell Sam too", "Sam", "+16045550199")
        for (const page of [panel, window, other]) {
          await reads(page, "Sam")
          await reads(page, "+1 (604) 555-0199 · Not in your Contacts")
          assert.equal(await card(page).locator("img").count(), 0)
        }

        await kiro.queueTurn({ steps: [{ do: "wait-cancel" }] })
        await card(window).getByRole("button", { name: "Send" }).click()
        for (const page of [panel, window, other]) {
          await reads(page, "You chose Send")
          await reads(page, "+1 (604) 555-0199 · Not in your Contacts")
        }
        assert.deepEqual(errors, [])
      } finally {
        await panel.close()
        await otherWindow.close()
        await hostWindow.close()
      }
    } finally {
      mac.remove()
    }
  },
)
