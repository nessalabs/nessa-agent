import { randomUUID } from "node:crypto"
import { STRESS } from "../../../../scripts/mcp-test-server/scenarios/stress.mjs"
import { viewUntil } from "../lib/replica-pair.mjs"

export const pair = { needs: [] }

const CHATS = 6
const KILLS = 3
const READABLE_MS = 20_000

async function readable(client, id) {
  const end = Date.now() + READABLE_MS
  let failed
  do {
    try {
      await client.conversation.read(id)
      return null
    } catch (error) {
      failed = error
    }
    await new Promise((resolve) => setTimeout(resolve, 250))
  } while (Date.now() < end)
  return String(failed?.message ?? failed)
}

export default async function leaderKillMidSaveStep(pair, step, failures) {
  const before = failures.length
  const ids = []
  const kills = []
  for (let kill = 0; kill < KILLS; kill += 1) {
    const leader = await pair.leader(30_000 + pair.ttlMs * 4).catch((error) => {
      failures.push(`leaderKillMidSave: ${error.message}`)
      return null
    })
    if (!leader) return false
    const client = await pair.connect(leader)
    const fresh = Array.from({ length: CHATS }, () => randomUUID())
    for (const id of fresh) {
      await client.conversation.create({ conversationId: id, agent: pair.agent })
      await client.conversation.submit(
        client.conversation.prepare(
          id,
          `${STRESS.stream} mid save ${step.index ?? 0}.${kill}`,
        ),
      )
    }
    ids.push(...fresh)
    await viewUntil(
      client,
      fresh.at(-1),
      (view) => view.messages.some((each) => each.status === "running"),
      30_000,
    )
    client.close()
    const epoch = leader.epoch()
    leader.kill()
    await leader.exited(5_000)
    await pair.start(leader.slot)
    const next = await pair.leader(30_000 + pair.ttlMs * 4).catch((error) => {
      failures.push(`leaderKillMidSave: ${error.message}`)
      return null
    })
    if (!next) return false
    kills.push({ epoch, next: next.epoch() })
    const successor = await pair.connect(next)
    try {
      for (const id of ids) {
        const refused = await readable(successor, id)
        if (refused)
          failures.push(
            `leaderKillMidSave: kill ${kill}: the new leader still refuses chat ${id} after ${READABLE_MS} ms: ${refused}`,
          )
      }
    } finally {
      successor.close()
    }
    if (failures.length > before) break
  }
  step.evidence = { chats: ids.length, kills }
  return failures.length === before
}
