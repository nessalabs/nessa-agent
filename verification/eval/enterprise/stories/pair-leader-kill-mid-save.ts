import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { leader, processOf, standingBy } from "../pair-leader.ts"

const CHATS = 6
const KILLS = 3
const READABLE_MS = 20_000

export default story(
  {
    rule: "LEAD-001",
    scenario: "kills-mid-save-leave-every-chat-readable",
    needs: ["world.pair", "fault.kill", "records.read"],
    world: { gateway: gateway.pair(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const chats: string[] = []
    let current = await leader(world, abort)
    for (let kill = 0; kill < KILLS; kill += 1) {
      const client = await people.owner.client({ replica: current.slot })
      for (let chat = 0; chat < CHATS; chat += 1) {
        const { conversationId } = await client.conversation.create({ agent: "codex" })
        await client.conversation.submit(
          client.conversation.prepare(conversationId, `mid save ${kill}.${chat}`),
        )
        chats.push(conversationId)
      }
      await world.faults.kill(processOf(current), "SIGKILL")
      const next = await leader(world, abort, current)
      await world.faults.restart(processOf(current))
      await standingBy(world, abort, current.slot)
      const successor = await people.owner.client({ replica: next.slot })
      const bounded = AbortSignal.any([abort, AbortSignal.timeout(READABLE_MS)])
      for (const conversationId of chats)
        await waitFor(
          () =>
            successor.conversation.read(conversationId).then(
              () => true,
              () => false,
            ),
          (readable) => readable,
          bounded,
          `chat ${conversationId} to be readable on the next leader after kill ${kill}`,
        )
      current = next
    }
  },
)
