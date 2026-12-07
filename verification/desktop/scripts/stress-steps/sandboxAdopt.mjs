import { mkdtempSync, rmSync, writeFileSync } from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import {
  SAYS,
  STRESS,
  stressScenario,
} from "../../../../scripts/mcp-test-server/scenarios/stress.mjs"
import { startReplicaPair, viewUntil } from "../lib/replica-pair.mjs"
import {
  SANDBOX_AGENT,
  alive,
  leaderFront,
  recordedRunners,
  runnerWrapper,
} from "../lib/sandbox-gateway.mjs"

export const pair = { needs: [] }

const INSTANCE = "sandbox-adopt"

async function turn(client, conversationId, text, wanted, ms) {
  await client.conversation.submit(client.conversation.prepare(conversationId, text))
  const view = await viewUntil(
    client,
    conversationId,
    (each) => each.messages?.some((message) => wanted(message, text)),
    ms,
  )
  return view?.messages?.some((message) => wanted(message, text)) ? view : null
}

export default async function sandboxAdoptStep(outer, step, failures) {
  const before = failures.length
  const say = (message) => failures.push(`sandboxAdopt: ${message}`)
  const scratch = mkdtempSync(join(tmpdir(), "nessa-sandbox-adopt-"))
  const scenario = join(scratch, "stress.json")
  writeFileSync(scenario, JSON.stringify(stressScenario({ agent: SANDBOX_AGENT })))
  let replicas = []
  let front
  let own
  let client
  let successor
  try {
    const { wrapper, standIn } = runnerWrapper(scratch, "sandboxAdopt", scenario)
    front = await leaderFront(() => replicas)
    own = await startReplicaPair({
      postgres: outer.postgres,
      agent: SANDBOX_AGENT,
      scenario,
      instance: INSTANCE,
      ttlMs: outer.ttlMs,
      environment: {
        NESSA_SANDBOX_PROVIDER: "local-process",
        NESSA_SANDBOX_RUNNER: wrapper,
        NESSA_SANDBOX_MCP_STAND_IN: standIn,
        NESSA_SANDBOX_RUNNER_URL: front.url,
        NESSA_SANDBOX_LOST_RUNNER_MS: "60000",
      },
    })
    replicas = own.replicas
    await own.start("b")
    const leader = await own.leader()
    client = await own.connect(leader)
    const id = crypto.randomUUID()
    await client.conversation.create({ conversationId: id, agent: SANDBOX_AGENT })
    const completed = (message, text) =>
      message.userText === text && message.status === "completed"
    const first = `${STRESS.reply} before an adopt ${step.index ?? 0}`
    if (!(await turn(client, id, first, completed, 120_000))) {
      say("the first sandbox turn never completed on the leader")
      return false
    }
    const awake = (await client.conversation.read(id)).sandbox
    const runners = recordedRunners(own.directory).filter(alive)
    if (awake?.state !== "awake" || runners.length !== 1) {
      say(
        `before the leader change the sandbox is ${JSON.stringify(awake)} with ${runners.length} runners`,
      )
      return false
    }
    const cut = `${STRESS.cut} sandbox adopt ${step.index ?? 0}`
    const running = (message, text) =>
      message.userText === text && message.status === "running"
    if (!(await turn(client, id, cut, running, 60_000))) {
      say("the turn to carry across the leader change never ran")
      return false
    }
    client.close()
    client = null
    const epoch = leader.epoch()
    const killedAt = Date.now()
    leader.kill()
    await leader.exited(5_000)
    const next = await own.leader(30_000 + own.ttlMs * 4)
    if (!(next.epoch() > epoch))
      say(`the new leader's epoch ${next.epoch()} is not above ${epoch}`)
    await own.start(leader.slot)
    successor = await own.connect(next)
    const carried = await viewUntil(
      successor,
      id,
      (view) =>
        view.messages?.some(
          (each) =>
            each.retried === true && each.userText === cut && each.status === "completed",
        ),
      120_000,
    )
    const done = carried?.messages?.find(
      (each) =>
        each.retried === true && each.userText === cut && each.status === "completed",
    )
    if (!done)
      say(
        `the new leader did not carry the cut turn on: ${JSON.stringify(
          carried?.unreadable ??
            carried?.messages?.map((each) => [each.status, each.retried, each.userText]),
        )}`,
      )
    else if (!JSON.stringify(done).includes(SAYS.resumed))
      say("the carried-on turn does not say it finished")
    const adopted = (await successor.conversation.read(id)).sandbox
    if (adopted?.state !== "awake" || adopted.generation !== awake.generation)
      say(
        `after the leader change the sandbox is ${JSON.stringify(adopted)}, not generation ${awake.generation} awake`,
      )
    const after = recordedRunners(own.directory).filter(alive)
    if (after.length !== 1 || after[0] !== runners[0])
      say(`the runner ${runners[0]} was not adopted: now ${after.join(", ") || "none"}`)
    const last = `${STRESS.reply} after an adopt ${step.index ?? 0}`
    if (!(await turn(successor, id, last, completed, 120_000)))
      say("a turn after the adopt never completed")
    const final = (await successor.conversation.read(id)).sandbox
    if (final?.generation !== awake.generation)
      say(`the turn after the adopt ran on generation ${final?.generation}`)
    step.evidence = {
      epoch,
      next: next.epoch(),
      generation: awake.generation,
      runner: runners[0],
      carriedInMs: Date.now() - killedAt,
    }
  } catch (error) {
    say(`could not run: ${error.message}\n${own?.logs().slice(-6000) ?? ""}`)
  } finally {
    client?.close()
    successor?.close()
    const left = own ? recordedRunners(own.directory).filter(alive) : []
    await own?.close().catch(() => {})
    for (const pid of left) {
      try {
        process.kill(pid, "SIGKILL")
      } catch {
        continue
      }
    }
    await front?.close()
    rmSync(scratch, { recursive: true, force: true })
  }
  return failures.length === before
}
