import { randomUUID } from "node:crypto"
import { CannotRun, log } from "../lib/cli.mjs"
import { waitFor } from "../lib/gateway-stack.mjs"
import { alive, startSandboxGateway } from "../lib/sandbox-gateway.mjs"
import { explain } from "../lib/stress-shared.mjs"

export const plan = {
  knob: "sandboxTurns",
  default: 1,
  what: "a chat on a gateway whose turns run in org sandboxes (local-process provider, the real runner unprivileged): its first turn wakes a sandbox and runs the agent inside it, the view shows it awake and the slot is parked after the turn, a second turn runs in the same generation, a reset puts it asleep and stops its runner, and the next turn wakes the next generation",
  after: 352,
}

const INSTANCE = "sandbox-turn"

export default async function sandboxTurnStep(run, step, failures) {
  const say = (message) => failures.push(`sandboxTurn: ${message}`)
  let stack
  try {
    stack = await startSandboxGateway(run, { name: "sandboxTurn", instance: INSTANCE })
  } catch (error) {
    if (error instanceof CannotRun) throw error
    say(`the sandbox gateway did not start: ${explain(error)}`)
    return
  }
  const { client } = stack
  try {
    const conversationId = await stack.begin(step, " in a sandbox", { say })
    if (!conversationId) return
    const turn = (extra) => stack.turn(conversationId, step, extra, { say })
    const awake = await stack.sandbox(
      conversationId,
      (sandbox) => sandbox?.state === "awake",
    )
    if (awake?.state !== "awake")
      say(`after the first turn the sandbox is ${JSON.stringify(awake)}`)
    const first = awake?.generation
    log(`sandboxTurn: generation ${first} awake`)
    const parked = async (label) => {
      const ended = await waitFor(
        async () =>
          (await client.conversation.read(conversationId)).lease?.state === "ended",
        15_000,
      )
      if (!ended) say(`the ${label} turn's slot was not parked after it settled`)
    }
    await parked("first")
    if (stack.pidFiles().length !== 1)
      say(`expected one runner, found ${stack.pidFiles().join(", ") || "none"}`)
    await turn(" again in the same sandbox")
    const again = await stack.sandbox(
      conversationId,
      (sandbox) => sandbox?.state === "awake",
    )
    if (again?.generation !== first)
      say(`the second turn moved the sandbox from ${first} to ${again?.generation}`)
    await parked("second")
    const stale = await client.wire
      .request("conversation.resetSandbox", {
        conversationId,
        requestId: randomUUID(),
        expectedLease: 1_000_000,
      })
      .then(
        (answer) => ({ answer }),
        (error) => ({ error }),
      )
    if (!explain(stale.error ?? "").includes("conversation_configuration_changed"))
      say(
        `a reset after a lease it never read answered ${stale.error ? explain(stale.error) : JSON.stringify(stale.answer)}`,
      )
    const running = stack.runnerPids()
    const { lease } = await client.conversation.read(conversationId)
    const reset = await client.wire.request("conversation.resetSandbox", {
      conversationId,
      requestId: randomUUID(),
      expectedLease: lease?.revision ?? 0,
    })
    if (reset.sandbox?.state !== "asleep")
      say(`a reset answered ${JSON.stringify(reset.sandbox)}, not asleep`)
    const stopped = await waitFor(() => !running.some(alive), 30_000)
    if (!stopped || running.length === 0)
      say(
        `the reset left runners running: ${running.filter(alive).join(", ") || "none seen"}`,
      )
    await turn(" after a reset")
    const next = await stack.sandbox(
      conversationId,
      (sandbox) => sandbox?.state === "awake",
    )
    if (!(next?.generation > first))
      say(`after the reset the sandbox is at ${next?.generation}, not past ${first}`)
  } catch (error) {
    say(`the sandbox turn check failed: ${explain(error)}`)
  } finally {
    await stack.close()
  }
}
