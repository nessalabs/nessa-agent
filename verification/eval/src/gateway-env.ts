import { existsSync, mkdirSync } from "node:fs"
import { createServer } from "node:net"
import { delimiter, dirname, join, resolve } from "node:path"
import { fileURLToPath } from "node:url"
import type { Build, RunResult } from "./api.ts"

export const MOCK_AGENT_COMMANDS = resolve(
  dirname(fileURLToPath(import.meta.url)),
  "../node_modules/.bin",
)

export const STOP_GRACE_MS = 10_000
export const STOP_KILL_WAIT_MS = 5_000

export type HostEnvironment = Readonly<Record<string, string | undefined>>

export function freePort(): Promise<number> {
  return new Promise((done, fail) => {
    const server = createServer()
    server.once("error", fail)
    server.listen(0, "127.0.0.1", () => {
      const address = server.address()
      server.close(() =>
        typeof address === "object" && address !== null
          ? done(address.port)
          : fail(new Error("no port was assigned")),
      )
    })
  })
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
    ANTHROPIC_API_KEY: "signed-out-gateway-placeholder",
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

export function provisionApp(
  executable: string,
  env: Readonly<Record<string, string>>,
  namespace: string,
  run: (
    command: string,
    args: readonly string[],
    env: Readonly<Record<string, string>>,
  ) => RunResult,
): string {
  const made = run(
    executable,
    ["auth", "provision-surface", "--local", "--surface-id", APP_SURFACE],
    env,
  )
  if (made.status !== 0) throw new Error(`provisioning the app failed: ${made.stderr}`)
  const token = join(namespace, "auth", "surfaces", `${APP_SURFACE}.token`)
  if (!existsSync(token))
    throw new Error(`provisioning the app wrote no credential at ${token}`)
  return token
}

const APP_SURFACE = "nessa-panel"
