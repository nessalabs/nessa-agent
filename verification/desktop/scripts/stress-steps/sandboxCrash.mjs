import { randomUUID } from "node:crypto"
import { existsSync, readFileSync, writeFileSync } from "node:fs"
import { join } from "node:path"
import { STRESS } from "../../../../scripts/mcp-test-server/scenarios/stress.mjs"
import { CannotRun, log } from "../lib/cli.mjs"
import { waitFor } from "../lib/gateway-stack.mjs"
import { alive, processesUnder, startSandboxGateway } from "../lib/sandbox-gateway.mjs"
import { explain } from "../lib/stress-shared.mjs"

export const plan = {
  knob: "sandboxCrashes",
  default: 1,
  what: "a sandbox chat whose runner is killed while a turn runs: the turn ends once and is not completed, the chat can be read again once the sandbox has put the lost generation to sleep, nothing of that generation keeps running, and the next turn wakes the next generation with the workspace as the crash left it",
  after: 354,
}

const INSTANCE = "sandbox-crash"
const MARKER = "kept-across-crash.txt"
const LOST_RUNNER_MS = 3_000
const REOPENS_WITHIN_MS = 45_000

const summary = (view) =>
  view.messages.map((each) => [each.status, each.retried ?? false, each.userText])

export default async function sandboxCrashStep(run, step, failures) {
  const say = (message) => failures.push(`sandboxCrash: ${message}`)
  let stack
  try {
    stack = await startSandboxGateway(run, {
      name: "sandboxCrash",
      instance: INSTANCE,
      environment: {
        NESSA_SANDBOX_LOST_RUNNER_MS: String(LOST_RUNNER_MS),
        NESSA_SANDBOX_SWEEP_MS: "1000",
      },
    })
  } catch (error) {
    if (error instanceof CannotRun) throw error
    say(`the sandbox gateway did not start: ${explain(error)}`)
    return
  }
  const { client } = stack
  try {
    const conversationId = randomUUID()
    await stack.turn(conversationId, step, " before a crash", { create: true, say })
    const awake = await stack.sandbox(
      conversationId,
      (sandbox) => sandbox?.generation > 0,
    )
    const first = awake?.generation
    const workspace = stack.workspace(first)
    const [folder] = stack.instanceFolders(first)
    if (!workspace || !folder) {
      say(`generation ${first} has no workspace under ${stack.sandboxes}`)
      return
    }
    const kept = `written before the crash ${randomUUID()}`
    writeFileSync(join(workspace, MARKER), kept, { mode: 0o666 })
    const text = `${STRESS.wait} crash ${step.index ?? 0}`
    await client.conversation.submit(client.conversation.prepare(conversationId, text))
    const ran = await waitFor(
      async () =>
        (await client.conversation.read(conversationId)).messages.some(
          (each) => each.userText === text && each.status === "running",
        ),
      60_000,
    )
    if (!ran) {
      say("the turn to cut never ran")
      return
    }
    const runners = stack.liveRunners()
    if (runners.length !== 1) say(`expected one runner to kill, found ${runners.length}`)
    const killedAt = Date.now()
    for (const pid of runners) process.kill(pid, "SIGKILL")
    let view
    let refusals = 0
    const reopened = await waitFor(async () => {
      try {
        view = await client.conversation.read(conversationId)
      } catch (error) {
        if (!explain(error).includes("conversation_closed")) throw error
        refusals += 1
        return false
      }
      return view.messages.some(
        (each) => each.userText === text && each.status !== "running",
      )
    }, REOPENS_WITHIN_MS)
    const closedFor = Date.now() - killedAt
    if (!reopened) {
      say(
        `${REOPENS_WITHIN_MS} ms after its runner died the chat still ${view ? `shows ${JSON.stringify(summary(view))}` : "refuses reads as closed"}`,
      )
      return
    }
    const cut = view.messages.filter((each) => each.userText.endsWith(text))
    if (cut.length !== 1 || cut[0].status === "completed")
      say(`the cut turn is ${JSON.stringify(summary(view))}, not one turn ended early`)
    const slept = await stack.sandbox(
      conversationId,
      (sandbox) => sandbox?.state === "asleep" && sandbox.generation === first,
    )
    if (slept?.state !== "asleep" || slept.generation !== first)
      say(`after the crash the sandbox is ${JSON.stringify(slept)}`)
    const gone = await waitFor(
      () => !runners.some(alive) && processesUnder(folder).length === 0,
      15_000,
    )
    if (!gone)
      say(
        `generation ${first} still has processes: ${[...runners.filter(alive), ...processesUnder(folder)].join(", ")}`,
      )
    await stack.turn(conversationId, step, " after a crash", { say })
    const next = await stack.sandbox(
      conversationId,
      (sandbox) => sandbox?.state === "awake" && sandbox.generation > first,
    )
    if (next?.generation !== first + 1)
      say(`after the crash the sandbox is at ${next?.generation}, not ${first + 1}`)
    const restored = stack.workspace(first + 1)
    const found =
      restored && existsSync(join(restored, MARKER))
        ? readFileSync(join(restored, MARKER), "utf8")
        : null
    if (found !== kept)
      say(`the next generation's workspace holds ${JSON.stringify(found)} for the file`)
    const after = await client.conversation.read(conversationId)
    const again = after.messages.filter((each) => each.userText.endsWith(text))
    if (again.length !== 1 || again[0].status === "completed")
      say(`after the next turn the cut turn is ${JSON.stringify(summary(after))}`)
    log(
      `sandboxCrash: generation ${first} lost, the chat was closed for ${closedFor} ms (${refusals} reads refused), generation ${first + 1} answered`,
    )
    if (run.evidence)
      writeFileSync(
        join(run.evidence, "sandbox-crash.json"),
        `${JSON.stringify({ lostRunnerMs: LOST_RUNNER_MS, closedForMs: closedFor, refusedReads: refusals }, null, 2)}\n`,
      )
  } catch (error) {
    say(`the sandbox crash check failed: ${explain(error)}`)
  } finally {
    await stack.close()
  }
}
