import assert from "node:assert/strict"
import { gateway, mock, story, waitFor, type PersonClient } from "../../src/index.ts"
import { newChat, sendText } from "../../src/client-steps.ts"

const SOCKETS = 4
const CONVERSATIONS = 8
const ROUNDS = 2

export default story(
  {
    rule: "ENTSCALE-001",
    scenario: "gateway-concurrent-sockets-and-conversations",
    needs: ["world.local", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, seed, abort }) => {
    const clients: PersonClient[] = []
    try {
      for (let index = 0; index < SOCKETS; index += 1) {
        clients.push(await people.owner.connect())
      }
      const codex = world.agent("codex")
      const created: { readonly id: string; readonly client: PersonClient }[] = []

      for (let index = 0; index < CONVERSATIONS; index += 1) {
        const client = clients[index % clients.length]!
        const made = await newChat(client, { agent: "codex" })
        created.push({ id: made.conversationId, client })
      }

      for (let round = 0; round < ROUNDS; round += 1) {
        for (const [index, entry] of created.entries()) {
          const prompt = `scale-s${seed}-r${round}-c${index}`
          const reply = `scale-reply-${seed}-${round}-${index}`
          await codex.queueTurn({
            steps: [{ do: "text", chunks: [reply] }, { do: "end" }],
          })
          await sendText(entry.client, entry.id, prompt)
          const settled = await waitFor(
            async () => {
              const view = await entry.client.calls.sessions.get({
                conversationId: entry.id,
              })
              return (
                view.messages.find(
                  (each) => each.userText === prompt && each.status === "completed",
                ) ?? null
              )
            },
            (found) => found !== null,
            AbortSignal.any([abort, AbortSignal.timeout(30_000)]),
            `scale turn ${prompt} to complete`,
          )
          assert.ok(settled)
        }
      }

      const listings = await Promise.all(
        clients.map((client) => client.calls.sessions.list()),
      )
      for (const listed of listings) {
        const ids = new Set(listed.conversations.map((each) => each.conversationId))
        for (const entry of created) {
          assert.equal(ids.has(entry.id), true, `socket listed conversation ${entry.id}`)
        }
      }
    } finally {
      for (const client of clients) client.close()
    }
  },
)
