import assert from "node:assert/strict"
import { gateway, mock, story, waitFor, type PersonClient } from "../../src/index.ts"
import { STEP_MS, waitForTurn } from "../turns.ts"
import { newChat, sendText } from "../../src/client-steps.ts"

const FRESH_BURST = 24
const FRESH_CLIENTS = 3
const WINDOW_MESSAGE = "first message from a new session beside a burst"

async function runBurstConversation(
  client: PersonClient,
  index: number,
  abort: AbortSignal,
): Promise<void> {
  const created = await newChat(client, { agent: "codex" })
  const text = `burst conversation ${index}`
  await sendText(client, created.conversationId, text)
  const { turn } = await waitForTurn(
    client,
    created.conversationId,
    new Set(),
    text,
    abort,
    `burst conversation ${index} to complete`,
  )
  assert.equal(turn.status, "completed")
}

export default story(
  {
    rule: "TURN-001",
    scenario: "first-message-from-a-new-session",
    needs: ["world.local", "agent.mock", "world.window.chromium"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ people, abort }) => {
    const primary = await people.owner.app()
    const catalog = await primary.calls.agents.list()
    const expectedModel = catalog.agents.find(
      (agent) => agent.agent === "codex",
    )?.defaultModel
    const before = new Set(
      (await primary.calls.sessions.list()).conversations.map(
        (row) => row.conversationId,
      ),
    )

    const clients: PersonClient[] = []
    const burst: Promise<void>[] = []
    try {
      for (let i = 0; i < FRESH_CLIENTS; i += 1)
        clients.push(await people.owner.connect())
      const window = await people.owner.window("chromium")
      const field = window.page.getByRole("textbox", { name: "Message" }).first()
      await field.waitFor({ state: "visible", timeout: STEP_MS })

      for (let i = 0; i < FRESH_BURST; i += 1)
        burst.push(runBurstConversation(clients[i % FRESH_CLIENTS], i, abort))

      await field.fill(WINDOW_MESSAGE)
      await window.page
        .getByRole("button", { name: "Send" })
        .first()
        .click({ timeout: STEP_MS })

      const listed = await waitFor(
        async () => {
          const rows = (await primary.calls.sessions.list()).conversations.filter(
            (row) => !before.has(row.conversationId),
          )
          for (const row of rows) {
            const view = await primary.calls.sessions.get({
              conversationId: row.conversationId,
            })
            if (view.messages.some((each) => each.userText === WINDOW_MESSAGE))
              return row.conversationId
          }
          return undefined
        },
        (id) => id !== undefined,
        abort,
        "the conversation started from the window home to be listed",
      )
      assert.ok(listed !== undefined)

      const { view, turn } = await waitForTurn(
        primary,
        listed,
        new Set(),
        WINDOW_MESSAGE,
        abort,
        "the window's first message to complete",
      )
      assert.equal(turn.status, "completed")
      assert.equal(view.runtime?.model, expectedModel)
      await window.page.getByText("Mock reply.").first().waitFor({ timeout: STEP_MS })
      assert.equal(
        await window.page.locator("[data-send-failure], [data-unsent-row]").count(),
        0,
      )
      await Promise.all(burst)
      assert.deepEqual(window.errors(), [])
    } finally {
      await Promise.allSettled(burst)
      for (const client of clients) client.close()
    }
  },
)
