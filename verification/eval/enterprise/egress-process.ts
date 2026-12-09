import { existsSync } from "node:fs"
import { connect } from "node:net"
import { repoRoot } from "../src/capabilities.ts"
import { gatewayExecutable } from "../src/gateway-env.ts"
import { systemProcesses, waitFor, type ChildProcessHandle } from "../src/index.ts"

export type EgressProcessHandle = {
  readonly url: string
  readonly workloadPort: number | undefined
  log(): string
  stop(): Promise<void>
}

async function waitListening(
  port: number,
  child: ChildProcessHandle,
  abort: AbortSignal,
): Promise<void> {
  await waitFor(
    async () => {
      if (child.exitStatus() !== undefined) {
        throw new Error(`nessa egress exited early:\n${child.output()}`)
      }
      return new Promise<boolean>((resolve) => {
        const socket = connect({ host: "127.0.0.1", port }, () => {
          socket.end()
          resolve(true)
        })
        socket.on("error", () => resolve(false))
      })
    },
    (open) => open,
    AbortSignal.any([abort, AbortSignal.timeout(30_000)]),
    `nessa egress to listen on 127.0.0.1:${port}`,
  )
}

export async function startEgressProcess(options: {
  readonly environment: Readonly<Record<string, string>>
  readonly port: number
  readonly workloadPort?: number
  readonly providerUrl: string
  readonly priceBook?: string
  readonly abort: AbortSignal
}): Promise<EgressProcessHandle> {
  const executable = gatewayExecutable(undefined, process.env, repoRoot, "stress")
  if (!existsSync(executable)) {
    throw new Error(`build gateway first (cargo build -p nessa-server): ${executable}`)
  }
  const processes = systemProcesses()
  const probe = processes.run(
    executable,
    ["egress", "serve", "--help"],
    { PATH: process.env.PATH ?? "" },
    "eval-egress-probe",
  )
  if (probe.status !== 0) {
    throw new Error(`${executable} has no \`egress serve\` subcommand`)
  }
  const env: Record<string, string> = {
    PATH: process.env.PATH ?? "",
    ...options.environment,
    NESSA_EGRESS_LISTEN: `127.0.0.1:${options.port}`,
    ...(options.workloadPort !== undefined
      ? { NESSA_EGRESS_WORKLOAD_LISTEN: `127.0.0.1:${options.workloadPort}` }
      : {}),
    NESSA_EGRESS_ANTHROPIC_URL: options.providerUrl,
    NESSA_EGRESS_OPENAI_URL: `${options.providerUrl}/v1`,
    ...(options.priceBook !== undefined
      ? { NESSA_EGRESS_PRICE_BOOK: options.priceBook }
      : {}),
  }
  const child = processes.spawn({
    command: executable,
    args: ["egress", "serve"],
    env,
    tag: "eval-egress",
  })

  const stop = async () => {
    if (child.exitStatus() === undefined && child.pid > 0) {
      processes.signalGroup(child.pid, "SIGCONT")
      processes.signalGroup(child.pid, "SIGKILL")
      await child.exited
    }
  }

  try {
    await waitListening(options.port, child, options.abort)
    if (options.workloadPort !== undefined) {
      await waitListening(options.workloadPort, child, options.abort)
    }
  } catch (error) {
    await stop()
    throw error
  }

  return {
    url: `http://127.0.0.1:${options.port}`,
    workloadPort: options.workloadPort,
    log: () => child.output(),
    stop,
  }
}
