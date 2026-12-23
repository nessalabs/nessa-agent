import {
  chmodSync,
  existsSync,
  mkdirSync,
  readdirSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from "node:fs"
import { connect, createServer, type Server, type Socket } from "node:net"
import { dirname, join } from "node:path"
import type {
  AgentKind,
  AgentLaunch,
  HarnessVariant,
  ProcessContext,
  RecordRow,
  RecordSource,
} from "./api.ts"
import { evalRoot, repoRoot } from "./capabilities.ts"
import type { LocalGatewayOptions } from "./gateway.ts"
import {
  appTokenOf,
  EVAL_BUILD_COMMAND,
  freePort,
  gatewayEnvironment,
  gatewayExecutable,
  type HostEnvironment,
  keptByGateway,
  provisionOwner,
  STOP_GRACE_MS,
  writeAgentConfig,
} from "./gateway-env.ts"
import { healthRecords, waitHealthy } from "./gateway-health.ts"
import { mergeRecordSources } from "./records.ts"

export const SANDBOX_RUNNERS_RECORD = "sandbox.runners"

export type SandboxGatewayOptions = LocalGatewayOptions & {
  readonly runnerExecutable?: string
  readonly forward?: readonly number[]
  readonly isRoot?: () => boolean
}

export type SandboxRunnerRow = {
  readonly instance: string
  readonly pid: number
}

export function sandboxRunnerExecutable(
  explicit: string | undefined,
  host: HostEnvironment,
  root: string,
): string {
  return (
    explicit ??
    host.NESSA_SANDBOX_RUNNER ??
    join(root, "target/debug/nessa-sandbox-runner")
  )
}

const shellQuote = (word: string) => `'${word.replaceAll("'", "'\\''")}'`

export function sandboxAgentProgram(kind: AgentKind): string {
  const launches = JSON.parse(
    readFileSync(
      join(repoRoot, "verification/agents/golden/sandbox-launch.json"),
      "utf8",
    ),
  ) as Record<string, { readonly spec: { readonly executable: string } }>
  if (!Object.hasOwn(launches, kind))
    throw new Error(`no ${kind} agent runs in a sandbox`)
  return launches[kind]!.spec.executable
}

export function openAgentControlSteps(control: string): readonly string[] {
  return [
    `chmod o+x ${shellQuote(dirname(control))} ${shellQuote(dirname(dirname(control)))}`,
    `chmod -R a+rwX ${shellQuote(control)}`,
  ]
}

export function sandboxRunnerPids(sandboxesDir: string): readonly SandboxRunnerRow[] {
  const instancesDir = join(sandboxesDir, "instances")
  if (!existsSync(instancesDir)) return []
  const found: SandboxRunnerRow[] = []
  for (const entry of readdirSync(instancesDir, { withFileTypes: true })) {
    if (!entry.isDirectory()) continue
    const pidFile = join(instancesDir, entry.name, "runner.pid")
    if (!existsSync(pidFile)) continue
    const first = readFileSync(pidFile, "utf8").trim().split(/\s+/)[0] ?? ""
    if (!/^\d+$/.test(first)) continue
    const parsed = Number(first)
    if (Number.isInteger(parsed) && parsed > 0)
      found.push({ instance: entry.name, pid: parsed })
  }
  return found.sort((a, b) => a.instance.localeCompare(b.instance))
}

export function sandboxRecords(url: string, sandboxesDir: string): RecordSource {
  const runnerSource: RecordSource = {
    records: [SANDBOX_RUNNERS_RECORD],
    async rows(record): Promise<readonly RecordRow[]> {
      if (record !== SANDBOX_RUNNERS_RECORD) return []
      return sandboxRunnerPids(sandboxesDir).map((row) => ({
        record: SANDBOX_RUNNERS_RECORD,
        key: [row.instance],
        value: row,
      }))
    },
  }
  return mergeRecordSources([healthRecords(url), runnerSource])
}

export type ForwardBridge = {
  readonly port: number
  readonly socket: string
  close(): Promise<void>
}

export async function startForwardBridge(
  port: number,
  socket: string,
): Promise<ForwardBridge> {
  const sockets = new Set<Socket>()
  const server: Server = createServer((from) => {
    const up = connect(port, "127.0.0.1")
    sockets.add(from)
    sockets.add(up)
    const drop = () => {
      sockets.delete(from)
      sockets.delete(up)
    }
    from.pipe(up).pipe(from)
    from.on("error", () => up.destroy())
    up.on("error", () => from.destroy())
    from.on("close", drop)
    up.on("close", drop)
  })
  await new Promise<void>((resolve, reject) => {
    server.once("error", reject)
    server.listen(socket, () => resolve())
  })
  return {
    port,
    socket,
    close: () =>
      new Promise<void>((resolve) => {
        for (const sock of sockets) sock.destroy()
        sockets.clear()
        server.close(() => resolve())
      }),
  }
}

export type SandboxAgent = Pick<
  AgentLaunch,
  "kind" | "control" | "command" | "stagedRuntime" | "args"
>

function sandboxAgentSteps(
  scratch: string,
  agents: readonly SandboxAgent[],
): readonly string[] {
  if (agents.length === 0) return []
  const install = agents.flatMap((agent) => {
    const program = sandboxAgentProgram(agent.kind)
    const source = join(scratch, `agent-${agent.kind}`)
    const argv = [agent.command, ...agent.stagedRuntime, ...agent.args]
    writeFileSync(source, `#!/bin/sh\nexec ${argv.map(shellQuote).join(" ")}\n`)
    return [
      `mkdir -p "$view"${shellQuote(dirname(program))}`,
      `install -m 755 ${shellQuote(source)} "$view"${shellQuote(program)}`,
      ...openAgentControlSteps(agent.control),
    ]
  })
  return [
    `view="$(mktemp -d ${shellQuote(join(scratch, "fs.XXXXXX"))})"`,
    'previous=""',
    "count=$#",
    'while [ "$count" -gt 0 ]; do',
    '  word="$1"',
    "  shift",
    '  if [ "$previous" = "--root" ]; then',
    '    mkdir -p "$word"',
    '    mount --bind "$word" "$view"',
    '    word="$view"',
    "  fi",
    '  previous="$word"',
    '  set -- "$@" "$word"',
    "  count=$((count - 1))",
    "done",
    'chmod 755 "$view"',
    'mkdir -p /workspace "$view/workspace"',
    'mount --bind "$view/workspace" /workspace',
    ...install,
  ]
}

export interface SandboxForward {
  readonly address?: string
  readonly port: number
  readonly socket: string
}

const LOOPBACK = "127.0.0.1"

export function writeSandboxWrapper(
  scratch: string,
  runner: string,
  forwards: readonly SandboxForward[],
  inside: {
    readonly agents?: readonly SandboxAgent[]
    readonly steps?: readonly string[]
  } = {},
): string {
  const wrapper = join(scratch, "runner")
  const bridge = join(evalRoot, "src/sandbox-netns-inside.ts")
  const forwardSpec = forwards
    .map(({ address = LOOPBACK, port, socket }) => `${address}:${port}@${socket}`)
    .join(",")
  const addresses = new Set(
    forwards.flatMap(({ address }) => (address === undefined ? [] : [address])),
  )
  const readyPrefix = join(scratch, "netns-ready")
  const insideScript = [
    "ip link set lo up",
    ...[...addresses].map((address) => `ip addr add ${shellQuote(address)}/32 dev lo`),
    'ready="$0"',
    `${shellQuote(process.execPath)} ${shellQuote(bridge)} ${shellQuote(forwardSpec)} "$ready" &`,
    "tries=0",
    'while [ ! -e "$ready" ] && [ "$tries" -lt 200 ]; do sleep 0.05; tries=$((tries + 1)); done',
    'rm -f "$ready"',
    'exec "$@"',
  ].join("\n")
  const script = [
    "#!/bin/sh",
    "set -eu",
    'if [ -z "${NESSA_EVAL_NETNS_ENTERED:-}" ]; then',
    '  NESSA_EVAL_NETNS_ENTERED=1 exec unshare -m --propagation private "$0" "$@"',
    "fi",
    "unset NESSA_EVAL_NETNS_ENTERED",
    ...sandboxAgentSteps(scratch, inside.agents ?? []),
    ...(inside.steps ?? []),
    `ready="$(mktemp -u ${shellQuote(`${readyPrefix}.XXXXXX`)})"`,
    `exec unshare -n --pid --fork --kill-child --mount-proc sh -c ${shellQuote(insideScript)} "$ready" ${shellQuote(runner)} "$@"`,
    "",
  ].join("\n")
  writeFileSync(wrapper, script, { mode: 0o755 })
  chmodSync(wrapper, 0o755)
  return wrapper
}

export function sandbox(options: SandboxGatewayOptions = {}): HarnessVariant {
  return {
    name: "sandbox",
    provides: [
      "world.sandbox.root",
      "world.local",
      "records.read",
      "fault.kill",
      "clock.real",
    ],
    capabilities: {
      hasPage: false,
      hasSimClock: false,
      needsRoot: true,
      hasPostgres: false,
    },
    async prepare(context: ProcessContext) {
      const host = options.host ?? process.env
      const isRoot = options.isRoot ?? (() => process.getuid?.() === 0)
      if (!isRoot())
        throw new Error("root sandboxes with network namespaces require root (uid 0)")
      const executable = gatewayExecutable(
        options.executable,
        host,
        repoRoot,
        context.build,
      )
      if (!existsSync(executable))
        throw new Error(
          context.build === "eval"
            ? `build the eval binary first (${EVAL_BUILD_COMMAND}), or set NESSA_EVAL_BINARY`
            : "build the gateway first (cargo build -p nessa-server), or set MCP_LIVE_NESSA",
        )
      const runner = sandboxRunnerExecutable(options.runnerExecutable, host, repoRoot)
      if (!existsSync(runner))
        throw new Error(
          `no sandbox runner at ${runner} (build it with cargo build -p nessa-sandbox-runner, or set NESSA_SANDBOX_RUNNER)`,
        )
      const root = dirname(context.controlDir)
      const directory = join(root, "gateway")
      const scratch = join(root, "sandbox")
      mkdirSync(directory, { mode: 0o700 })
      mkdirSync(scratch, { mode: 0o755 })
      const bridges: ForwardBridge[] = []
      const dispose = async () => {
        try {
          await Promise.allSettled(bridges.map((bridge) => bridge.close()))
        } finally {
          rmSync(scratch, { recursive: true, force: true })
          rmSync(directory, { recursive: true, force: true })
        }
      }
      try {
        const port = await freePort()
        for (const targetPort of [port, ...(options.forward ?? [])]) {
          bridges.push(
            await startForwardBridge(
              targetPort,
              join(scratch, `forward-${targetPort}.sock`),
            ),
          )
        }
        const wrapper = writeSandboxWrapper(scratch, runner, bridges, {
          agents: context.agents,
        })
        const env = gatewayEnvironment(
          {
            environment: {
              ...options.environment,
              NESSA_SANDBOX_PROVIDER: "local-process",
              NESSA_SANDBOX_RUNNER: wrapper,
              NESSA_EVAL_CONTROL: context.controlDir,
            },
            port,
            instance: options.instance ?? "eval-sandbox",
          },
          directory,
          host,
        )
        const ownerTokenFile = provisionOwner(executable, env, directory, context.run)
        const namespace = join(
          directory,
          env.NESSA_STAGE,
          "instances",
          env.NESSA_INSTANCE,
        )
        const appTokenFile = appTokenOf(namespace)
        if (context.agents !== undefined && context.agents.length > 0)
          writeAgentConfig(
            join(namespace, "config.json"),
            join(directory, "workspace"),
            context.agents,
          )
        const sandboxesDir = join(namespace, "sandboxes")
        const url = `http://127.0.0.1:${port}`
        return {
          gateway: { url, ownerTokenFile, appTokenFile, directory, namespace },
          records: sandboxRecords(url, sandboxesDir),
          command: { process: "gateway", executable, env },
          dispose,
          processes: [
            {
              name: "gateway",
              needs: [],
              command: executable,
              args: [
                "server",
                ...(context.webWindow === undefined ? [] : ["--web", context.webWindow]),
                ...(options.serverArgs ?? []),
              ],
              env,
              startTimeoutMs: 60_000,
              acknowledges: context.build === "eval",
              graceMs: STOP_GRACE_MS,
              leaves: () => [
                ...keptByGateway(directory),
                ...sandboxRunnerPids(sandboxesDir).map((row) => row.pid),
              ],
              ready: (_child, abort) => waitHealthy(url, abort),
            },
          ],
        }
      } catch (error) {
        await dispose()
        throw error
      }
    },
  }
}
