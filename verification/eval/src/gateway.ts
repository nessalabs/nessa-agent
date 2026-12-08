import { existsSync, mkdirSync, rmSync } from "node:fs"
import { dirname, join } from "node:path"
import type { HarnessVariant, ProcessContext, RecordSource } from "./api.ts"
import { repoRoot } from "./capabilities.ts"
import {
  EVAL_BUILD_COMMAND,
  freePort,
  gatewayEnvironment,
  gatewayExecutable,
  type HostEnvironment,
  provisionOwner,
  STOP_GRACE_MS,
} from "./gateway-env.ts"
import { realTimer, type Timer } from "./time.ts"

export type LocalGatewayOptions = {
  readonly executable?: string
  readonly instance?: string
  readonly environment?: Readonly<Record<string, string>>
  readonly serverArgs?: readonly string[]
  readonly host?: HostEnvironment
}

export async function waitHealthy(
  url: string,
  abort: AbortSignal,
  timer: Timer = realTimer(),
): Promise<void> {
  while (!abort.aborted) {
    try {
      const response = await fetch(`${url}/health`, { signal: abort })
      if (response.ok) return
    } catch {
      if (abort.aborted) return
    }
    await timer.sleep(100, abort)
  }
}

function healthRecords(url: string): RecordSource {
  return {
    records: ["gateway.health"],
    async rows(record) {
      if (record !== "gateway.health") return []
      const response = await fetch(`${url}/health`)
      const text = await response.text()
      let value: unknown
      try {
        value = JSON.parse(text)
      } catch {
        value = text
      }
      return [{ record, key: [1], value: { status: response.status, body: value } }]
    },
  }
}

function local(options: LocalGatewayOptions = {}): HarnessVariant {
  return {
    name: "local",
    provides: ["world.local", "records.read", "fault.kill", "clock.real"],
    capabilities: {
      hasPage: false,
      hasSimClock: false,
      needsRoot: false,
      hasPostgres: false,
    },
    async prepare(context: ProcessContext) {
      const host = options.host ?? process.env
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
      const directory = join(dirname(context.controlDir), "gateway")
      mkdirSync(directory, { mode: 0o700 })
      const dispose = async () => rmSync(directory, { recursive: true, force: true })
      try {
        const port = await freePort()
        const env = gatewayEnvironment(
          {
            environment: {
              ...options.environment,
              NESSA_EVAL_CONTROL: context.controlDir,
            },
            port,
            instance: options.instance ?? "eval",
          },
          directory,
          host,
        )
        const ownerTokenFile = provisionOwner(executable, env, directory, context.run)
        const url = `http://127.0.0.1:${port}`
        return {
          gateway: { url, ownerTokenFile, directory },
          records: healthRecords(url),
          dispose,
          processes: [
            {
              name: "gateway",
              needs: [],
              command: executable,
              args: ["server", ...(options.serverArgs ?? [])],
              env,
              startTimeoutMs: 60_000,
              acknowledges: context.build === "eval",
              graceMs: STOP_GRACE_MS,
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

export const gateway = { local }
