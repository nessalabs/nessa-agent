import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { handedOver, lastMessage, leader, standingBy } from "../pair-leader.ts"
import { newChat, sendText } from "../../src/client-steps.ts"

const CHATS = 6
const KILLS = 3
const PARTS = 160
const BETWEEN_MS = 25

const streamingTurn = {
  steps: [
    {
      do: "text",
      chunks: Array.from({ length: PARTS }, (_, index) => `part ${index} `),
      delayMs: BETWEEN_MS,
    },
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
        await agents.codex.queueTurn(streamingTurn)
        const { sessionId: conversationId } = await newChat(client, { agent: "codex" })
        await sendText(client, conversationId, `mid save ${kill}.${chat}`)
        await waitFor(
          () => lastMessage(client, conversationId),
          (message) => message?.status === "running" && message.parts.length > 0,
          abort,
          `chat ${kill}.${chat} to stream on the leader`,
        )
        await handedOver(agents.codex, abort, `mid save ${kill}.${chat}`)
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
            successor.sessions.get({ sessionId: conversationId }).then(
              () => ({ ok: true }),
              (error: unknown) => ({ ok: false, why: String(error) }),
            ),
          (read) => read.ok,
          abort,
          `chat ${conversationId} to be readable on the next leader after kill ${kill}`,
        )
      for (const conversationId of chats)
        await waitFor(
          () => lastMessage(successor, conversationId),
          (message) => message?.status === "completed",
          abort,
          `chat ${conversationId} to end completed on the next leader after kill ${kill}`,
        )
      const cut = await lastMessage(successor, chats.at(-1) as string)
      assert.equal(cut?.retried, true, "the chat streaming at the kill was carried on")
      await world.faults.restart(current.process)
      await standingBy(world, abort, current.slot)
      current = next
    }
  },
)
