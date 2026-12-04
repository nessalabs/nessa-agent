import { randomUUID } from "node:crypto"
import { SAYS, STRESS } from "../../../../scripts/mcp-test-server/scenarios/stress.mjs"
import { viewUntil } from "../lib/replica-pair.mjs"

/**
 * leaderKill (two-replica check, ADR 1705): the leading replica is killed
 * while a turn runs. The waiting replica takes the lease at a higher epoch
 * once the dead one's deadline passes, replays the shared records, and
 * carries the cut-off turn on, exactly as one gateway restarting would. The
 * killed slot is started again and waits as the new follower.
 *
 * Runs only in `two-replica.mjs`, which hands it the replica pair; it has no
 * `plan`, so the one-gateway stress plan never schedules it.
 */
export default async function leaderKillStep(pair, step, failures) {
  const before = failures.length
  const leader = await pair.leader()
  const follower = pair.replicas.find((each) => each !== leader && each.running())
  if (!follower) {
    failures.push("leaderKill: no replica is waiting beside the leader")
    return false
  }
  const client = await pair.connect(leader)
  const id = randomUUID()
  const text = `${STRESS.cut} leader kill ${step.index ?? 0}`
  await client.conversation.create({ conversationId: id, agent: pair.agent })
  await client.conversation.submit(client.conversation.prepare(id, text))
  const running = await viewUntil(
    client,
    id,
    (view) =>
      view.messages.some((each) => each.userText === text && each.status === "running"),
    60_000,
  )
  client.close()
  if (
    !running?.messages.some((each) => each.userText === text && each.status === "running")
  ) {
    failures.push(
      `leaderKill: the turn never ran on the leader: ${JSON.stringify(running?.messages?.map((each) => each.status))}`,
    )
    return false
  }
  const epoch = leader.epoch()
  const killedAt = Date.now()
  leader.kill()
  await leader.exited(5_000)
  const next = await pair.leader(30_000 + pair.ttlMs * 4).catch((error) => {
    failures.push(`leaderKill: ${error.message}`)
    return null
  })
  if (!next) return false
  if (next === leader) failures.push("leaderKill: the killed replica still answers")
  const tookOver = Date.now() - killedAt
  if (!(next.epoch() > epoch))
    failures.push(
      `leaderKill: the new leader's epoch ${next.epoch()} is not above ${epoch}`,
    )
  // The killed slot comes back as a new incarnation, and waits.
  await pair.start(leader.slot)
  const successor = await pair.connect(next)
  try {
    const resumed = await viewUntil(
      successor,
      id,
      (view) =>
        view.messages.some(
          (each) =>
            each.retried === true &&
            each.userText === text &&
            each.status === "completed",
        ),
      90_000,
    )
    const done = resumed?.messages.find(
      (each) =>
        each.retried === true && each.userText === text && each.status === "completed",
    )
    if (!done)
      failures.push(
        `leaderKill: the new leader did not carry the cut-off turn on: ${JSON.stringify(
          resumed?.messages?.map((each) => [
            each.status,
            each.retried,
            each.userText.slice(0, 60),
          ]),
        )}`,
      )
    else if (!JSON.stringify(done).includes(SAYS.resumed))
      failures.push("leaderKill: the carried-on turn does not say it finished")
  } finally {
    successor.close()
  }
  step.evidence = { epoch, next: next.epoch(), tookOverMs: tookOver }
  return failures.length === before
}
