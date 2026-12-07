import { randomUUID } from "node:crypto"
import { existsSync, readFileSync, writeFileSync } from "node:fs"
import { join } from "node:path"
import { CannotRun, log } from "../lib/cli.mjs"
import { waitFor } from "../lib/gateway-stack.mjs"
import { alive, startSandboxGateway } from "../lib/sandbox-gateway.mjs"
import { explain } from "../lib/stress-shared.mjs"

export const plan = {
  knob: "sandboxSleeps",
  default: 1,
  what: "a sandbox chat left idle past a two second window: the view shows it asleep, its runner is gone and a snapshot is kept, and the next turn wakes the next generation with the first turn's workspace file in it; the wake time is written to the evidence",
  after: 353,
}

const INSTANCE = "sandbox-sleep"
const IDLE_MS = 2_000
const MARKER = "kept-across-sleep.txt"

export default async function sandboxSleepStep(run, step, failures) {
  const say = (message) => failures.push(`sandboxSleep: ${message}`)
  let stack
  try {
    stack = await startSandboxGateway(run, {
      name: "sandboxSleep",
      instance: INSTANCE,
      environment: {
        NESSA_SANDBOX_IDLE_SLEEP_MS: String(IDLE_MS),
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
    const conversationId = await stack.begin(step, " before a sleep", { say })
    if (!conversationId) return
    const awake = await stack.sandbox(
      conversationId,
      (sandbox) => sandbox?.generation > 0,
    )
    const first = awake?.generation
    const workspace = stack.workspace(first)
    if (!workspace) {
      say(`generation ${first} has no workspace under ${stack.sandboxes}`)
      return
    }
    const text = `written before the sleep ${randomUUID()}`
    writeFileSync(join(workspace, MARKER), text, { mode: 0o666 })
    const running = stack.runnerPids()
    const seen = new Set()
    const asleep = await waitFor(async () => {
      const { sandbox } = await client.conversation.read(conversationId)
      seen.add(sandbox?.state)
      return sandbox?.state === "asleep" && sandbox.generation === first
    }, 60_000)
    if (!asleep) say(`the idle sandbox never slept; it was ${[...seen].join(", ")}`)
    const stopped = await waitFor(() => !running.some(alive), 30_000)
    if (!stopped || running.length === 0)
      say(`the sleep left runners: ${running.filter(alive).join(", ") || "none seen"}`)
    if (stack.snapshots().length === 0) say("the sleep kept no snapshot")
    const asked = Date.now()
    await stack.turn(conversationId, step, " after a sleep", { say })
    const woke = Date.now() - asked
    const next = await stack.sandbox(
      conversationId,
      (sandbox) => sandbox?.state === "awake" && sandbox.generation > first,
    )
    if (next?.generation !== first + 1)
      say(`after the sleep the sandbox is at ${next?.generation}, not ${first + 1}`)
    const restored = stack.workspace(first + 1)
    const found =
      restored && existsSync(join(restored, MARKER))
        ? readFileSync(join(restored, MARKER), "utf8")
        : null
    if (found !== text)
      say(`the woken workspace holds ${JSON.stringify(found)} for the first turn's file`)
    const measures = stack.measures()
    const read = (measure, phase = null) =>
      measures
        .filter((each) => each.measure === measure && each.phase === phase)
        .map((each) => each.value)
    const hello = read("nessa.sandbox.wake.duration", "hello")
    const providerStart = read("nessa.sandbox.wake.duration", "provider_start")
    const snapshotBytes = read("nessa.sandbox.snapshot.bytes")
    const awakeSeconds = read("nessa.sandbox.awake.seconds")
    if (read("nessa.sandbox.wakes").length !== 2 || hello.length !== 2)
      say(
        `two wakes were measured as ${read("nessa.sandbox.wakes").length} wakes and ${hello.length} hellos`,
      )
    if (
      providerStart.length !== 2 ||
      hello.some((seconds, at) => seconds < providerStart[at])
    )
      say(
        `the wakes' provider starts ${JSON.stringify(providerStart)} do not fit inside their hellos ${JSON.stringify(hello)}`,
      )
    const [setup, restore, dial] = ["runner_setup", "restore", "dial"].map((phase) =>
      read("nessa.sandbox.wake.duration", phase),
    )
    const adopt = read("nessa.sandbox.wake.duration", "adopt")
    if ([setup, restore, dial].some((phase) => phase.length !== 2) || adopt.length < 2)
      say(
        `the two wakes' runner phases were measured as setup ${JSON.stringify(setup)}, restore ${JSON.stringify(restore)}, dial ${JSON.stringify(dial)}, adopt ${JSON.stringify(adopt)}`,
      )
    else if (
      hello.some((seconds, at) => seconds < setup[at]) ||
      setup.some((seconds, at) => seconds < restore[at])
    )
      say(
        `the runner's setup ${JSON.stringify(setup)} and restore ${JSON.stringify(restore)} do not fit inside the hellos ${JSON.stringify(hello)}`,
      )
    if (snapshotBytes.length !== 1 || !(snapshotBytes[0] > 0))
      say(`the sleep's snapshot was measured as ${JSON.stringify(snapshotBytes)} bytes`)
    if (read("nessa.sandbox.snapshot.duration").length !== 1)
      say("the sleep's snapshot was not timed once")
    if (awakeSeconds.length !== 1 || !(awakeSeconds[0] * 1000 >= IDLE_MS))
      say(
        `the first generation's awake time was measured as ${JSON.stringify(awakeSeconds)} s, under its ${IDLE_MS} ms idle budget`,
      )
    log(
      `sandboxSleep: generation ${first} slept, ${first + 1} woke and answered in ${woke} ms`,
    )
    if (run.evidence)
      writeFileSync(
        join(run.evidence, "sandbox-sleep.json"),
        `${JSON.stringify({ idleMs: IDLE_MS, states: [...seen], wakeAndTurnMs: woke, hello, providerStart, setup, restore, dial, adopt, snapshotBytes, awakeSeconds }, null, 2)}\n`,
      )
  } catch (error) {
    say(`the sandbox sleep check failed: ${explain(error)}`)
  } finally {
    await stack.close()
  }
}
