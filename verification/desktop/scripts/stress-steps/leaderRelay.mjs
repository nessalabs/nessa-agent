import { randomUUID } from "node:crypto"
import { setTimeout as sleep } from "node:timers/promises"
import { SAYS, STRESS } from "../../../../scripts/mcp-test-server/scenarios/stress.mjs"
import { viewUntil } from "../lib/replica-pair.mjs"

export const pair = { needs: [] }

const DRAIN = 4010

async function closeCode(client, id, ms = 15_000) {
  const end = Date.now() + ms
  do {
    const failed = await client.conversation.read(id).then(
      () => null,
      (error) => error,
    )
    if (failed) return failed.code ?? String(failed.message ?? failed)
    await sleep(100)
  } while (Date.now() < end)
  return "still open"
}

async function standingBy(replica, ms = 30_000) {
  const end = Date.now() + ms
  do {
    if (replica.standingBy() && (await replica.healthy())) return true
    await sleep(100)
  } while (Date.now() < end)
  return false
}

async function echoThrough(pair, replica, label, failures) {
  const client = await pair.connect(replica)
  const id = randomUUID()
  const text = `${STRESS.reply} relay ${label}`
  await client.conversation.create({ conversationId: id, agent: pair.agent })
  await client.conversation.submit(client.conversation.prepare(id, text))
  const view = await viewUntil(
    client,
    id,
    (seen) =>
      seen.messages.some((each) => each.userText === text && each.status === "completed"),
    60_000,
  )
  const done = view?.messages?.find(
    (each) => each.userText === text && each.status === "completed",
  )
  if (!done || !JSON.stringify(done).includes(`${SAYS.echo}${text}`))
    failures.push(
      `leaderRelay: a turn through the standby ${replica.slot} did not complete: ${JSON.stringify(
        view?.unreadable ?? view?.messages?.map((each) => each.status),
      )}`,
    )
  return { client, id }
}

export default async function leaderRelayStep(pair, step, failures) {
  const before = failures.length
  const leader = await pair.leader()
  const standby = pair.replicas.find((each) => each !== leader && each.running())
  if (standby && !(await standingBy(standby))) {
    failures.push(`leaderRelay: replica ${standby.slot} never stood by`)
    return false
  }
  if (!standby) {
    failures.push("leaderRelay: no replica is standing by beside the leader")
    return false
  }
  const first = await echoThrough(pair, standby, `${step.index ?? 0} first`, failures)
  if (standby.leads())
    failures.push("leaderRelay: the standby served by itself instead of relaying")

  leader.kill()
  await leader.exited(5_000)
  const lost = await closeCode(first.client, first.id)
  first.client.close()
  if (lost === DRAIN)
    failures.push("leaderRelay: a leader that died sent 4010 through the relay")
  const next = await pair.leader(30_000 + pair.ttlMs * 4).catch((error) => {
    failures.push(`leaderRelay: ${error.message}`)
    return null
  })
  if (!next) return false
  const restarted = await pair.start(leader.slot)
  if (!(await standingBy(restarted))) {
    failures.push(`leaderRelay: the restarted replica ${restarted.slot} never stood by`)
    return false
  }

  const second = await echoThrough(
    pair,
    restarted,
    `${step.index ?? 0} after failover`,
    failures,
  )
  const old = await second.client.conversation
    .read(first.id)
    .catch((error) => ({ failed: String(error.message ?? error) }))
  if (
    !old?.messages?.some(
      (each) =>
        each.userText.startsWith(`${STRESS.reply} relay`) && each.status === "completed",
    )
  )
    failures.push(
      `leaderRelay: the reconnected client did not see the first turn: ${JSON.stringify(old?.failed ?? old?.messages?.map((each) => each.status))}`,
    )

  const drainedAt = Date.now()
  const stopping = next.stop()
  const drained = await closeCode(second.client, second.id)
  await stopping
  second.client.close()
  if (drained !== DRAIN)
    failures.push(
      `leaderRelay: a draining leader closed a relayed socket with ${drained}, not ${DRAIN}`,
    )
  const after = await pair.leader(30_000 + pair.ttlMs * 4).catch((error) => {
    failures.push(`leaderRelay: ${error.message}`)
    return null
  })
  if (after) {
    const tookOver = Date.now() - drainedAt
    await pair.start(next.slot)
    step.evidence = { lost, drained, drainTakeoverMs: tookOver }
  }
  return failures.length === before
}
