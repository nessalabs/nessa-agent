import { execFileSync } from "node:child_process"
import { randomUUID } from "node:crypto"
import { writeFileSync } from "node:fs"
import { join } from "node:path"
import { STRESS } from "../../../../scripts/mcp-test-server/scenarios/stress.mjs"
import { CannotRun, log } from "../lib/cli.mjs"
import { agentTurn, waitFor } from "../lib/gateway-stack.mjs"
import { SANDBOX_AGENT, alive, startSandboxGateway } from "../lib/sandbox-gateway.mjs"
import { explain, prompt } from "../lib/stress-shared.mjs"

export const plan = {
  knob: "sandboxLostWakes",
  default: 1,
  what: "a sandbox chat whose first wake is lost (its runner comes up after the wake budget, out of the provider's sight): the message is refused as unavailable within the budget, the view says so, a message sent again wakes the next generation and completes, and the late runner of the abandoned generation is refused when it dials and changes nothing",
  after: 355,
}

const INSTANCE = "sandbox-lost-wake"
const WAKE_MS = 3_000
const LATE_S = 8

function runnersOf(root) {
  try {
    return execFileSync("pgrep", ["-f", `nessa-sandbox-runner.*${root}`], {
      encoding: "utf8",
    })
      .split("\n")
      .map(Number)
      .filter((pid) => pid > 0)
  } catch {
    return []
  }
}

export default async function sandboxLostWakeStep(run, step, failures) {
  const say = (message) => failures.push(`sandboxLostWake: ${message}`)
  let stack
  try {
    stack = await startSandboxGateway(run, {
      name: "sandboxLostWake",
      instance: INSTANCE,
      before: [
        'case "$1:$root" in',
        "  archive:*) ;;",
        "  *-g1/fs)",
        '    if [ -z "$NESSA_LATE_RUNNER" ]; then',
        '      NESSA_LATE_RUNNER=1 setsid "$0" "$@" >"$(dirname "$0")/late.log" 2>&1 </dev/null &',
        "      exit 0",
        "    fi",
        `    sleep ${LATE_S}`,
        '    mkdir -p "$root"',
        "    ;;",
        "esac",
      ].join("\n"),
      environment: {
        NESSA_SANDBOX_WAKE_MS: String(WAKE_MS),
        NESSA_SANDBOX_SWEEP_MS: "1000",
      },
    })
  } catch (error) {
    if (error instanceof CannotRun) throw error
    say(`the sandbox gateway did not start: ${explain(error)}`)
    return
  }
  const { client } = stack
  const conversationId = randomUUID()
  const abandoned = `sbx-${conversationId}`
  const lateRunners = () => runnersOf(`${stack.sandboxes}.*-g1/fs`)
  try {
    const text = prompt(run, STRESS.reply, step, " through a lost wake")
    const asked = Date.now()
    const first = await agentTurn(client, conversationId, text, {
      agent: SANDBOX_AGENT,
      create: true,
      seconds: 60,
    }).then(
      ({ turn }) => `a turn that ended ${turn.status}`,
      (error) => explain(error),
    )
    const refusedIn = Date.now() - asked
    if (!first.includes("could not be opened"))
      say(`the message through a lost wake was answered with ${first}`)
    if (refusedIn > WAKE_MS + 5_000)
      say(
        `the lost wake was given up after ${refusedIn} ms, past its ${WAKE_MS} ms budget`,
      )
    const lost = await stack.sandbox(
      conversationId,
      (sandbox) => sandbox?.state === "unavailable",
    )
    if (lost?.state !== "unavailable" || lost.generation !== 1)
      say(`after the lost wake the view shows ${JSON.stringify(lost)}`)
    await stack.turn(conversationId, step, " after a lost wake", { say })
    const next = await stack.sandbox(
      conversationId,
      (sandbox) => sandbox?.state === "awake",
    )
    if (next?.generation !== 2)
      say(`the message sent again ran on ${JSON.stringify(next)}, not generation 2`)
    const refused = await waitFor(
      () =>
        stack.gateway
          .log()
          .split("\n")
          .some(
            (line) =>
              line.includes("runner credential refused") && line.includes(abandoned),
          ),
      (LATE_S + 20) * 1000,
    )
    if (!refused) say("the abandoned generation's late runner was never seen refused")
    const after = await client.conversation.read(conversationId)
    if (after.sandbox?.state !== "awake" || after.sandbox.generation !== 2)
      say(`the late runner moved the sandbox to ${JSON.stringify(after.sandbox)}`)
    const turns = after.messages.map((each) => each.status)
    if (turns.filter((status) => status === "completed").length !== 1)
      say(`the chat's turns are ${JSON.stringify(turns)}, not one completed`)
    if (stack.liveRunners().length !== 1)
      say(`the provider runs ${stack.liveRunners().length} runners, not one`)
    log(
      `sandboxLostWake: the lost wake was refused in ${refusedIn} ms, generation 2 answered, the late runner was refused`,
    )
    if (run.evidence)
      writeFileSync(
        join(run.evidence, "sandbox-lost-wake.json"),
        `${JSON.stringify({ wakeBudgetMs: WAKE_MS, refusedInMs: refusedIn }, null, 2)}\n`,
      )
  } catch (error) {
    say(`the lost wake check failed: ${explain(error)}`)
  } finally {
    const late = lateRunners()
    for (const pid of late) if (alive(pid)) process.kill(pid, "SIGKILL")
    await stack.close()
  }
}
