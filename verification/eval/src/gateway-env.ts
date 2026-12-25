import { randomInt } from "node:crypto"
import {
  chmodSync,
  existsSync,
  mkdirSync,
  readdirSync,
  readFileSync,
  writeFileSync,
} from "node:fs"
import { createServer } from "node:net"
import { basename, delimiter, dirname, join, resolve } from "node:path"
import { fileURLToPath } from "node:url"
import type { AgentLaunch, Build, RunResult } from "./api.ts"

export const MOCK_AGENT_COMMANDS = resolve(
  dirname(fileURLToPath(import.meta.url)),
  "../node_modules/.bin",
)

export const STOP_GRACE_MS = 10_000
export const STOP_KILL_WAIT_MS = 5_000

export type HostEnvironment = Readonly<Record<string, string | undefined>>

export const FREE_PORTS = { from: 20_000, to: 27_000 } as const

function listens(port: number): Promise<boolean> {
  return new Promise((done, fail) => {
    const server = createServer()
    server.once("error", (error: NodeJS.ErrnoException) =>
      error.code === "EADDRINUSE" || error.code === "EACCES" ? done(false) : fail(error),
    )
    server.listen(port, "127.0.0.1", () => server.close(() => done(true)))
  })
}

const handedOut = new Set<number>()

export async function freePort(): Promise<number> {
  for (let tries = FREE_PORTS.to - FREE_PORTS.from; tries > 0; tries -= 1) {
    const port = randomInt(FREE_PORTS.from, FREE_PORTS.to)
    if (handedOut.has(port)) continue
    handedOut.add(port)
    if (await listens(port)) return port
  }
  throw new Error(`no free port from ${FREE_PORTS.from} to ${FREE_PORTS.to}`)
}

export const EVAL_BUILD_COMMAND =
  "CARGO_TARGET_DIR=target/eval-binary cargo build -p nessa-server --features nessa-server/terminals,nessa-server/eval -p nessa-mcp -p nessa-eval-control"

export function gatewayExecutable(
  explicit: string | undefined,
  variables: HostEnvironment,
  repoRoot: string,
  build: Build = "stress",
): string {
  if (explicit !== undefined) return explicit
  return build === "eval"
    ? (variables.NESSA_EVAL_BINARY ?? join(repoRoot, "target/eval-binary/debug/nessa"))
    : (variables.MCP_LIVE_NESSA ?? join(repoRoot, "target/debug/nessa"))
}

const KEPT_FROM_HOST = [
  "PATH",
  "TMPDIR",
  "RUST_LOG",
  "DBUS_SESSION_BUS_ADDRESS",
  "XDG_RUNTIME_DIR",
]

export const SIGNED_OUT_KEY = "signed-out-gateway-placeholder"

export function signedOutEnvironment(
  directory: string,
  host: HostEnvironment,
): Record<string, string> {
  const kept: Record<string, string> = {}
  for (const name of KEPT_FROM_HOST) {
    const value = host[name]
    if (value !== undefined) kept[name] = value
  }
  return {
    ...kept,
    HOME: join(directory, "home"),
    ANTHROPIC_API_KEY: SIGNED_OUT_KEY,
    OPENCODE_API_KEY: SIGNED_OUT_KEY,
    KIRO_API_KEY: SIGNED_OUT_KEY,
  }
}

export type GatewayEnvironmentOptions = {
  readonly environment?: Readonly<Record<string, string>>
  readonly port: number
  readonly instance: string
}

export function gatewayEnvironment(
  options: GatewayEnvironmentOptions,
  directory: string,
  host: HostEnvironment,
): Record<string, string> {
  mkdirSync(join(directory, "workspace"))
  mkdirSync(join(directory, "home"))
  const environment = { ...signedOutEnvironment(directory, host), ...options.environment }
  return {
    ...environment,
    PATH: [MOCK_AGENT_COMMANDS, environment.PATH].filter(Boolean).join(delimiter),
    NESSA_STAGE: "ci",
    NESSA_PORT: String(options.port),
    NESSA_DATA_DIR: directory,
    NESSA_INSTANCE: options.instance,
  }
}

export function provisionOwner(
  executable: string,
  env: Readonly<Record<string, string>>,
  directory: string,
  run: (
    command: string,
    args: readonly string[],
    env: Readonly<Record<string, string>>,
  ) => RunResult,
): string {
  const token = join(directory, "owner.token")
  const init = run(
    executable,
    ["auth", "init", "--local", "--owner-token-file", token],
    env,
  )
  if (init.status !== 0) throw new Error(`provisioning failed: ${init.stderr}`)
  return token
}

export const POSTGRES_URL_VARIABLES = [
  "NESSA_EVAL_POSTGRES_URL",
  "NESSA_STRESS_POSTGRES_URL",
] as const

export function postgresUrl(host: HostEnvironment): string | undefined {
  for (const name of POSTGRES_URL_VARIABLES) {
    const value = host[name]
    if (value !== undefined && value !== "") return value
  }
  return undefined
}

export const AUTHORITY_BUILD = EVAL_BUILD_COMMAND

export function authorityExecutable(host: HostEnvironment, root: string): string {
  return host.NESSA_ENTERPRISE_EVAL ?? gatewayExecutable(undefined, host, root, "eval")
}

export function fakeKmsExecutable(host: HostEnvironment, root: string): string {
  return host.NESSA_FAKE_KMS ?? join(root, "target/debug/nessa-fake-kms")
}

export function keptByGateway(directory: string): number[] {
  return readdirSync(directory, { recursive: true, encoding: "utf8" })
    .filter((path) => basename(dirname(path)) === "kept" && path.endsWith(".json"))
    .flatMap((path) => {
      try {
        const record: unknown = JSON.parse(readFileSync(join(directory, path), "utf8"))
        if (typeof record !== "object" || record === null) return []
        const owner = Object.hasOwn(record, "owner")
          ? (record as { owner: unknown }).owner
          : undefined
        const pid = Object.hasOwn(record, "os_pid")
          ? (record as { os_pid: unknown }).os_pid
          : undefined
        return owner === "nessa-gateway" && typeof pid === "number" ? [pid] : []
      } catch {
        return []
      }
    })
}

export function writeAgentConfig(
  path: string,
  workspace: string,
  agents: readonly AgentLaunch[],
  mcpServers: readonly unknown[] = [],
) {
  mkdirSync(dirname(path), { recursive: true, mode: 0o700 })
  const existing: unknown = existsSync(path) ? JSON.parse(readFileSync(path, "utf8")) : {}
  const config = typeof existing === "object" && existing !== null ? existing : {}
  writeFileSync(
    path,
    JSON.stringify({
      ...config,
      agents: {
        workspace,
        selected: agents[0].kind,
        mcpServers,
        runtimes: Object.fromEntries(
          agents.map((agent) => [
            agent.kind,
            {
              command: agent.command,
              stagedRuntime: agent.stagedRuntime,
              args: agent.args,
              model: agent.model,
              toolsEnabled: true,
            },
          ]),
        ),
      },
    }),
  )
  chmodSync(path, 0o600)
}

export function appTokenOf(namespace: string): string {
  const token = join(namespace, "auth", "surfaces", "nessa-panel.token")
  if (!existsSync(token)) throw new Error(`auth init wrote no app credential at ${token}`)
  return token
}
