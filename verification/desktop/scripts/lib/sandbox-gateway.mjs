import {
  chmodSync,
  copyFileSync,
  existsSync,
  mkdtempSync,
  readdirSync,
  readFileSync,
  readlinkSync,
  rmSync,
  writeFileSync,
} from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { SAYS, STRESS } from "../../../../scripts/mcp-test-server/scenarios/stress.mjs"
import { startLocalGateway } from "../../../../scripts/mcp-test-server/local-gateway.mjs"
import { CannotRun, log } from "./cli.mjs"
import { agentTurn, connectClient, scriptedLaunch, waitFor } from "./gateway-stack.mjs"
import { prompt } from "./stress-shared.mjs"
import { freePort, repoRoot } from "./server.mjs"

export const SANDBOX_AGENT = "claude"
const NOBODY = 65534

const quote = (word) => `'${String(word).replaceAll("'", "'\\''")}'`

function runnerBinary(name) {
  const runner =
    process.env.NESSA_SANDBOX_RUNNER ??
    join(repoRoot, "target/debug/nessa-sandbox-runner")
  if (!existsSync(runner))
    throw new CannotRun(`${name}: no runner; cargo build -p nessa-sandbox-runner`)
  return runner
}

function wrappers(scratch, runner, argv, before) {
  const agent = join(scratch, "claude-agent-acp")
  writeFileSync(agent, `#!/bin/sh\nexec ${argv.map(quote).join(" ")}\n`)
  chmodSync(agent, 0o755)
  const wrapper = join(scratch, "runner")
  const drop =
    process.getuid?.() === 0
      ? `if [ -n "$out" ]; then chown ${NOBODY}:${NOBODY} "$(dirname "$out")"; fi\nchown -R ${NOBODY}:${NOBODY} "$(dirname "$root")"\nd="$root"\nwhile [ "$d" != "/" ]; do chmod o+x "$d"; d="$(dirname "$d")"; done\nexec setpriv --reuid=${NOBODY} --regid=${NOBODY} --clear-groups -- ${quote(runner)} "$@"`
      : `exec ${quote(runner)} "$@"`
  writeFileSync(
    wrapper,
    [
      "#!/bin/sh",
      'root=""',
      'out=""',
      'previous=""',
      'for word in "$@"; do',
      '  if [ "$previous" = "--root" ]; then root="$word"; fi',
      '  if [ "$previous" = "--out" ]; then out="$word"; fi',
      '  previous="$word"',
      "done",
      'if [ -n "$root" ]; then',
      '  mkdir -p "$root/opt/nessa/agents/claude"',
      `  cp ${quote(agent)} "$root/opt/nessa/agents/claude/claude-agent-acp"`,
      "fi",
      ...(before ? [before] : []),
      drop,
      "",
    ].join("\n"),
  )
  chmodSync(wrapper, 0o755)
  return wrapper
}

/** The pids of the processes whose working directory is inside `folder`. */
export function processesUnder(folder) {
  const found = []
  for (const entry of readdirSync("/proc")) {
    if (!/^\d+$/.test(entry)) continue
    try {
      const cwd = readlinkSync(join("/proc", entry, "cwd"))
      if (cwd === folder || cwd.startsWith(`${folder}/`)) found.push(Number(entry))
    } catch {
      continue
    }
  }
  return found
}

export function alive(pid) {
  try {
    process.kill(pid, 0)
    return true
  } catch {
    return false
  }
}

/**
 * A gateway whose chats run in org sandboxes on the local-process provider,
 * with the real runner started through a wrapper that installs the scripted
 * agent. `before` is shell run in that wrapper ahead of the runner, with
 * `$root` set to the instance's root; `environment` adds gateway variables.
 */
export async function startSandboxGateway(run, { name, instance, before, environment }) {
  const runner = runnerBinary(name)
  const scratch = mkdtempSync(join(tmpdir(), `nessa-${instance}-`))
  chmodSync(scratch, 0o755)
  const launch = scriptedLaunch(SANDBOX_AGENT, { scenario: run.stack.scenario })
  const scenario = join(scratch, "scenario.json")
  if (existsSync(run.stack.scenario)) {
    copyFileSync(run.stack.scenario, scenario)
    chmodSync(scenario, 0o644)
  }
  const wrapper = wrappers(
    scratch,
    runner,
    launch.command.argv.map((word) => (word === run.stack.scenario ? scenario : word)),
    before,
  )
  let gateway
  try {
    gateway = await startLocalGateway({
      stage: "ci",
      agent: SANDBOX_AGENT,
      port: await freePort(),
      instance,
      agentArgv: launch.command.argv,
      stagedRuntime: launch.command.stagedRuntime,
      semanticArgs: launch.command.semanticArgs,
      model: launch.command.model,
      mcpServers: [],
      environment: {
        NESSA_SANDBOX_PROVIDER: "local-process",
        NESSA_SANDBOX_RUNNER: wrapper,
        ...environment,
      },
    })
  } catch (error) {
    rmSync(scratch, { recursive: true, force: true })
    throw error
  }
  const sandboxes = join(gateway.directory, "ci", "instances", instance, "sandboxes")
  let client
  try {
    client = await connectClient(gateway, instance)
  } catch (error) {
    await gateway.stop().catch(() => {})
    rmSync(scratch, { recursive: true, force: true })
    throw error
  }
  const pidFiles = () =>
    existsSync(sandboxes)
      ? readdirSync(sandboxes, { recursive: true })
          .map(String)
          .filter((path) => path.endsWith("runner.pid"))
      : []
  const runnerPids = () =>
    pidFiles()
      .map((path) => Number(readFileSync(join(sandboxes, path), "utf8").split(" ")[0]))
      .filter((pid) => Number.isInteger(pid) && pid > 0)
  const instanceFolders = (generation) => {
    const instances = join(sandboxes, "instances")
    return existsSync(instances)
      ? readdirSync(instances)
          .filter((entry) => entry.endsWith(`-g${generation}`))
          .map((entry) => join(instances, entry))
      : []
  }
  return {
    gateway,
    client,
    sandboxes,
    instanceFolders,
    workspace(generation) {
      const [folder] = instanceFolders(generation)
      return folder ? join(folder, "fs", "workspace") : null
    },
    snapshots() {
      const folder = join(sandboxes, "snapshots")
      return existsSync(folder)
        ? readdirSync(folder, { recursive: true }).map(String)
        : []
    },
    scratch,
    pidFiles,
    runnerPids,
    liveRunners: () => runnerPids().filter(alive),
    async sandbox(conversationId, wanted, ms = 30_000) {
      let last
      await waitFor(async () => {
        last = (await client.conversation.read(conversationId)).sandbox
        return wanted(last)
      }, ms)
      return last
    },
    async turn(conversationId, step, extra, { create = false, say, seconds = 120 } = {}) {
      const text = prompt(run, STRESS.reply, step, extra)
      const { view, turn } = await agentTurn(client, conversationId, text, {
        agent: SANDBOX_AGENT,
        create,
        seconds,
      })
      if (turn.status !== "completed")
        say(`the turn "${extra}" ended ${turn.status}, not completed`)
      if (!JSON.stringify(turn).includes(`${SAYS.echo}${text}`))
        say(`the turn "${extra}" did not carry the agent's echo`)
      return view
    },
    async close() {
      client.close()
      const pids = runnerPids()
      try {
        if (run.evidence)
          writeFileSync(join(run.evidence, `${instance}.gateway.log`), gateway.log())
      } finally {
        await gateway.stop().catch(() => {})
        const left = [
          ...new Set([...pids, ...processesUnder(join(sandboxes, "instances"))]),
        ].filter(alive)
        for (const pid of left) {
          try {
            process.kill(pid, "SIGKILL")
          } catch {
            continue
          }
        }
        if (left.length)
          log(`${name}: killed processes the gateway left running: ${left.join(", ")}`)
        rmSync(scratch, { recursive: true, force: true })
      }
    },
  }
}
