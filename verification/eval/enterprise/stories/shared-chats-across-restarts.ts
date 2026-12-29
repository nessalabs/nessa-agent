import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { join } from "node:path"
import {
  gateway,
  mock,
  person,
  seededRandom,
  story,
  waitFor,
  type PersonClient,
} from "../../src/index.ts"
import { gatewayExecutable } from "../../src/gateway-env.ts"
import { repoRoot } from "../../src/capabilities.ts"
import { startPersonalGateway, writeNativeConfig } from "../guest-topology.ts"
import { pairGateway } from "../pair-gateways.ts"
import { refused } from "../refusal.ts"
import { newChat } from "../../src/client-steps.ts"

const CHATS = 6
const ROUNDS = 4
const LONGEST_WAIT_TO_COME_BACK_MS = 120_000

export default story(
  {
    rule: "FOLLOW-029",
    scenario: "shared-chats-are-right-after-restarts-on-either-side",
    needs: ["world.local", "agent.mock"],
    world: {
      gateway: gateway.local(),
      people: { owner: person({ role: "owner" }) },
      agents: { codex: mock.codex() },
    },
  },
  async ({ world, people, agents, seed, abort }) => {
    assert.ok(world.gateway, "world has a gateway")
    const random = seededRandom(seed)
    writeNativeConfig(world.gateway.namespace, "127.0.0.1:0")
    await world.server.restart()
    let follower = await people.owner.app()
    const grantor = await startPersonalGateway(
      {
        executable: gatewayExecutable(undefined, process.env, repoRoot),
        instance: `eval-shared-chats-grantor-${seed}`,
        configPath: join(world.gateway.namespace, "config.json"),
      },
      abort,
    )
    let paired: Awaited<ReturnType<typeof pairGateway>> | undefined
    try {
      const chats = Array.from({ length: CHATS }, (): string => randomUUID())
      for (const conversationId of chats)
        await newChat(grantor.client, {
          sessionId: conversationId,
          agent: agents.codex.kind,
        })
      paired = await pairGateway(follower, grantor.client, grantor.listenAddress, abort)
      const { credentialId } = paired
      await follower.machines.setPeerGatewayCopied({
        peerKey: [...paired.peerKey],
        sessions: chats,
        keepBytes: 268_435_456,
      })

      const shared = new Set<string>()
      const change = async (client: PersonClient) => {
        const chat = random.pick(chats)
        if (shared.has(chat)) {
          await client.sharing.revokeGrant({ sessionId: chat, credentialId })
          shared.delete(chat)
        } else {
          await client.sharing.setGrant({
            sessionId: chat,
            credentialId,
            capabilities: ["read"],
          })
          shared.add(chat)
        }
      }
      const settled = async (what: string) => {
        const expected = [...shared].sort()
        await waitFor(
          async () => {
            const { items: conversations } = await follower.sessions.list()
            const shown = conversations
              .map((row) => row.sessionId)
              .filter((id) => chats.some((chat) => chat === id))
              .sort()
            return {
              sync: (await follower.machines.listPeerGateways()).items[0]?.sync,
              shown,
            }
          },
          ({ shown }) => JSON.stringify(shown) === JSON.stringify(expected),
          AbortSignal.any([abort, AbortSignal.timeout(LONGEST_WAIT_TO_COME_BACK_MS)]),
          `${what}: the follower to show ${expected.length} shared chats`,
        )
      }

      for (let index = 0; index < 4; index += 1) await change(grantor.client)
      await settled("before any restart")
      for (let round = 0; round < ROUNDS; round += 1) {
        await change(grantor.client)
        if (round % 2 === 0) await grantor.restart(async () => {}, abort)
        else {
          const restarting = world.server.restart()
          await change(grantor.client)
          await restarting
          follower = await people.owner.app()
        }
        await change(grantor.client)
        if (random.int(2) === 0) await settled(`round ${round}`)
      }
      if (shared.size === 0) await change(grantor.client)
      await settled("after the restarts")
      for (const chat of [...shared]) {
        await grantor.client.sharing.revokeGrant({
          sessionId: chat,
          credentialId,
        })
        shared.delete(chat)
      }
      await settled("after taking everything back")
      for (const chat of chats)
        await waitFor(
          async () => {
            const code = await refused(
              follower.sessions.get({ sessionId: chat }),
              (error) => (error as { code?: unknown }).code,
            )
            assert.ok(
              code === "session_not_found" || code === "busy",
              `a chat taken back must not open: ${String(code)}`,
            )
            return code
          },
          (code) => code === "session_not_found",
          AbortSignal.any([abort, AbortSignal.timeout(LONGEST_WAIT_TO_COME_BACK_MS)]),
          "the follower to know nothing of a chat that was taken back",
        )
    } finally {
      if (paired)
        await follower.machines
          .removePeerGateway({ peerKey: [...paired.peerKey] })
          .catch(() => {})
      await grantor.close()
    }
  },
)
