import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { lastMessage, leader, standingBy } from "../pair-leader.ts"

const CHATS = 6
const KILLS = 3
const CHUNKS = 160
const HOLD_MS = 3_000

const streamingTurn = {
  steps: [
    {
      do: "text",
      chunks: Array.from({ length: CHUNKS }, (_, index) => `part ${index} `),
    },
    { do: "pause", ms: HOLD_MS },
    { do: "end" },
  ],
}

type Read = { readonly ok: true } | { readonly ok: false; readonly why: string }

export default story(
  {
    rule: "LEAD-001",
    scenario: "kills-mid-save-leave-every-chat-readable",
    needs: ["world.pair", "fault.kill", "records.read"],
    world: { gateway: gateway.pair(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, agents, abort }) => {
    const chats: string[] = []
    let current = await leader(world, abort)
    for (let kill = 0; kill < KILLS; kill += 1) {
      const client = await people.owner.client({ replica: current.slot })
      for (let chat = 0; chat < CHATS; chat += 1) {
        await waitFor(
          () =>
            agents.codex.queueTurn(streamingTurn).then(
              () => true,
              (error: unknown) => {
                if (String(error).includes("has not played the turn queued before"))
                  return false
                throw error
              },
            ),
          (queued) => queued,
          abort,
          `the agent to take the turn queued before chat ${kill}.${chat}`,
        )
        const { conversationId } = await client.conversation.create({ agent: "codex" })
        await client.conversation.submit(
          client.conversation.prepare(conversationId, `mid save ${kill}.${chat}`),
        )
        await waitFor(
          () => lastMessage(client, conversationId),
          (message) => message?.status === "running",
          abort,
          `chat ${kill}.${chat} to stream on the leader`,
        )
        chats.push(conversationId)
      }
      const streaming = await lastMessage(client, chats.at(-1) as string)
      assert.equal(streaming?.status, "running", "the kill lands while a save streams")
      await world.faults.kill(current.process, "SIGKILL")
      const next = await leader(world, abort, current)
      const successor = await people.owner.client({ replica: next.slot })
      for (const conversationId of chats)
        await waitFor(
          (): Promise<Read> =>
            successor.conversation.read(conversationId).then(
              () => ({ ok: true }),
              (error: unknown) => ({ ok: false, why: String(error) }),
            ),
          (read) => read.ok,
          abort,
          `chat ${conversationId} to be readable on the next leader after kill ${kill}`,
        )
      await world.faults.restart(current.process)
      await standingBy(world, abort, current.slot)
      current = next
    }
  },
)
