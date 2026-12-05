import { randomUUID } from "node:crypto"
import {
  chmodSync,
  existsSync,
  mkdtempSync,
  readdirSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { SAYS, STRESS } from "../../../../scripts/mcp-test-server/scenarios/stress.mjs"
import { startLocalGateway } from "../../../../scripts/mcp-test-server/local-gateway.mjs"
import { CannotRun, log } from "../lib/cli.mjs"
import {
  agentTurn,
  connectClient,
  scriptedLaunch,
  waitFor,
} from "../lib/gateway-stack.mjs"
import { explain, prompt } from "../lib/stress-shared.mjs"
import { freePort, repoRoot } from "../lib/server.mjs"

export const plan = {
  knob: "sandboxTurns",
  default: 1,
  what: "a chat on a gateway whose turns run in org sandboxes (local-process provider, the real runner unprivileged): its first turn wakes a sandbox and runs the agent inside it, the view shows it awake and the slot is parked after the turn, a second turn runs in the same generation, a reset puts it asleep and stops its runner, and the next turn wakes the next generation",
  after: 352,
}

const INSTANCE = "sandbox-turn"
const AGENT = "claude"
const NOBODY = 65534

function runnerBinary() {
  const runner =
    process.env.NESSA_SANDBOX_RUNNER ??
    join(repoRoot, "target/debug/nessa-sandbox-runner")
  if (!existsSync(runner))
    throw new CannotRun("sandboxTurn: no runner; cargo build -p nessa-sandbox-runner")
  return runner
}

function wrappers(scratch, runner, argv) {
  const agent = join(scratch, "claude-agent-acp")
  writeFileSync(agent, `#!/bin/sh\nexec ${argv.map(quote).join(" ")}\n`)
  chmodSync(agent, 0o755)
  const wrapper = join(scratch, "runner")
  const drop =
    process.getuid?.() === 0
      ? `chown -R ${NOBODY}:${NOBODY} "$(dirname "$root")"\nd="$root"\nwhile [ "$d" != "/" ]; do chmod o+x "$d"; d="$(dirname "$d")"; done\nexec setpriv --reuid=${NOBODY} --regid=${NOBODY} --clear-groups -- ${quote(runner)} "$@"`
      : `exec ${quote(runner)} "$@"`
  writeFileSync(
    wrapper,
    [
      "#!/bin/sh",
      'root=""',
      'previous=""',
      'for word in "$@"; do',
      '  if [ "$previous" = "--root" ]; then root="$word"; fi',
      '  previous="$word"',
      "done",
      'if [ -n "$root" ]; then',
      '  mkdir -p "$root/opt/nessa/agents/claude"',
      `  cp ${quote(agent)} "$root/opt/nessa/agents/claude/claude-agent-acp"`,
      "fi",
      drop,
      "",
    ].join("\n"),
  )
  chmodSync(wrapper, 0o755)
  return wrapper
}

const quote = (word) => `'${String(word).replaceAll("'", "'\\''")}'`

function runnerProcesses(root) {
  if (!existsSync(root)) return []
  return readdirSync(root, { recursive: true })
    .map(String)
    .filter((path) => path.endsWith("runner.pid"))
}

function alive(pid) {
  try {
    process.kill(pid, 0)
    return true
  } catch {
    return false
  }
}

function runnerPids(root) {
  return runnerProcesses(root)
    .map((path) => Number(readFileSync(join(root, path), "utf8").split(" ")[0]))
    .filter((pid) => Number.isInteger(pid) && pid > 0)
}

async function sandboxOf(client, conversationId, wanted, ms = 30_000) {
  let last
  await waitFor(async () => {
    last = (await client.conversation.read(conversationId)).sandbox
    return wanted(last)
  }, ms)
  return last
}

export default async function sandboxTurnStep(run, step, failures) {
  const say = (message) => failures.push(`sandboxTurn: ${message}`)
  const runner = runnerBinary()
  const scratch = mkdtempSync(join(tmpdir(), "nessa-sandbox-turn-"))
  chmodSync(scratch, 0o755)
  const launch = scriptedLaunch(AGENT, { scenario: run.stack.scenario })
  const wrapper = wrappers(scratch, runner, launch.command.argv)
  let gateway
  try {
    gateway = await startLocalGateway({
      stage: "ci",
      agent: AGENT,
      port: await freePort(),
      instance: INSTANCE,
      agentArgv: launch.command.argv,
      stagedRuntime: launch.command.stagedRuntime,
      semanticArgs: launch.command.semanticArgs,
      model: launch.command.model,
      mcpServers: [],
      environment: {
        NESSA_SANDBOX_PROVIDER: "local-process",
        NESSA_SANDBOX_RUNNER: wrapper,
      },
    })
  } catch (error) {
    rmSync(scratch, { recursive: true, force: true })
    say(`the sandbox gateway did not start: ${explain(error)}`)
    return
  }
  const sandboxes = join(gateway.directory, "ci", "instances", INSTANCE, "sandboxes")
  const client = await connectClient(gateway, INSTANCE)
  try {
    const conversationId = randomUUID()
    const turn = async (extra, create = false) => {
      const text = prompt(run, STRESS.reply, step, extra)
      const { view, turn } = await agentTurn(client, conversationId, text, {
        agent: AGENT,
        create,
        seconds: 120,
      })
      if (turn.status !== "completed")
        say(`the turn "${extra}" ended ${turn.status}, not completed`)
      if (!JSON.stringify(turn).includes(`${SAYS.echo}${text}`))
        say(`the turn "${extra}" did not carry the agent's echo`)
      return view
    }
    await turn(" in a sandbox", true)
    const awake = await sandboxOf(
      client,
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
    if (runnerProcesses(sandboxes).length !== 1)
      say(`expected one runner, found ${runnerProcesses(sandboxes).join(", ") || "none"}`)
    await turn(" again in the same sandbox")
    const again = await sandboxOf(
      client,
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
    const running = runnerPids(sandboxes)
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
    const next = await sandboxOf(
      client,
      conversationId,
      (sandbox) => sandbox?.state === "awake",
    )
    if (!(next?.generation > first))
      say(`after the reset the sandbox is at ${next?.generation}, not past ${first}`)
  } catch (error) {
    say(`the sandbox turn check failed: ${explain(error)}`)
  } finally {
    client.close()
    const pids = runnerPids(sandboxes)
    await gateway.stop().catch(() => {})
    const left = pids.filter(alive)
    for (const pid of left) process.kill(pid, "SIGKILL")
    if (left.length)
      log(`sandboxTurn: killed runners the gateway left running: ${left.join(", ")}`)
    rmSync(scratch, { recursive: true, force: true })
  }
}
