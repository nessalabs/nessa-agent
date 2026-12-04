import { randomUUID } from "node:crypto"
import { STRESS } from "../../../../scripts/mcp-test-server/scenarios/stress.mjs"
import { TERM_ENDED_EXIT, viewUntil } from "../lib/replica-pair.mjs"

/**
 * leaderZombie (two-replica check, ADR 1705): the leading replica is paused
 * (SIGSTOP) in the middle of a turn whose agent keeps working. Its deadline
 * passes, the waiting replica takes the lease at a higher epoch, raises the
 * record store's fence, and carries the turn on. Then the paused one is
 * resumed: everything it still had to write (the agent's output that piled
 * up while it slept) is refused by the fence, and it learns from its lease
 * that it lost and exits with status 75 instead of serving.
 *
 * Checked: the zombie exits 75 within a few seconds of waking; the new
 * leader's view ends with the one carried-on turn and nothing the zombie
 * finished; the new leader keeps serving a further turn.
 *
 * Runs only in `two-replica.mjs`; no `plan`, so the one-gateway stress plan
 * never schedules it.
 */
export default async function leaderZombieStep(pair, step, failures) {
  const before = failures.length
  const zombie = await pair.leader()
  const client = await pair.connect(zombie)
  const id = randomUUID()
  const text = `${STRESS.pause} leader zombie ${step.index ?? 0}`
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
    failures.push("leaderZombie: the turn never ran on the leader")
    return false
  }
  const epoch = zombie.epoch()
  zombie.pause()
  try {
    const next = await pair.leader(30_000 + pair.ttlMs * 4).catch((error) => {
      failures.push(`leaderZombie: ${error.message}`)
      return null
    })
    if (!next) return false
    if (!(next.epoch() > epoch))
      failures.push(
        `leaderZombie: the new leader's epoch ${next.epoch()} is not above ${epoch}`,
      )
    const successor = await pair.connect(next)
    try {
      const carried = await viewUntil(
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
      if (
        !carried?.messages.some(
          (each) => each.retried === true && each.status === "completed",
        )
      )
        failures.push(
          `leaderZombie: the new leader did not carry the paused turn on: ${JSON.stringify(
            carried?.messages?.map((each) => [each.status, each.retried]),
          )}`,
        )
      const settled = JSON.stringify(
        carried?.messages?.map((each) => [each.executionId, each.status]),
      )
      // Wake the zombie: its late writes meet the raised fence.
      zombie.resume()
      if (!(await zombie.exited(pair.ttlMs * 4 + 5_000)))
        failures.push("leaderZombie: the resumed old leader kept running")
      else if (zombie.child.exitCode !== TERM_ENDED_EXIT)
        failures.push(
          `leaderZombie: the old leader exited ${zombie.child.exitCode ?? zombie.child.signalCode}, not ${TERM_ENDED_EXIT}`,
        )
      if (
        !/another replica leads the deployment|could not be renewed in time/.test(
          zombie.log(),
        )
      )
        failures.push("leaderZombie: the old leader did not say why it stopped")
      // Give any write it managed time to land, then compare.
      await new Promise((done) => setTimeout(done, 2_000))
      const after = await successor.conversation.read(id)
      const now = JSON.stringify(
        after.messages.map((each) => [each.executionId, each.status]),
      )
      if (now !== settled)
        failures.push(
          `leaderZombie: the old leader's late writes reached the records: ${settled} -> ${now}`,
        )
      // The new leader still serves.
      const further = `${STRESS.reply} after the zombie ${step.index ?? 0}`
      await successor.conversation.submit(successor.conversation.prepare(id, further))
      const served = await viewUntil(
        successor,
        id,
        (view) =>
          view.messages.some(
            (each) => each.userText === further && each.status === "completed",
          ),
        60_000,
      )
      if (
        !served?.messages.some(
          (each) => each.userText === further && each.status === "completed",
        )
      )
        failures.push(
          "leaderZombie: the new leader stopped serving after the zombie woke",
        )
      step.evidence = { epoch, next: next.epoch(), zombieExit: zombie.child.exitCode }
    } finally {
      successor.close()
    }
  } finally {
    zombie.resume()
  }
  // The zombie's slot comes back as a new incarnation, and waits.
  await pair.start(zombie.slot)
  return failures.length === before
}
