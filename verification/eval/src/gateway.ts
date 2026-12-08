import { existsSync, mkdirSync, mkdtempSync, realpathSync, rmSync } from "node:fs"
import { createServer } from "node:net"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { setTimeout as wait } from "node:timers/promises"
import type { HarnessVariant, ProcessContext, RecordSource } from "./api.ts"
import { gatewayBinaryPath, repoRoot } from "./capabilities.ts"

export type LocalGatewayOptions = {
  readonly executable?: string
  readonly instance?: string
  readonly environment?: Readonly<Record<string, string>>
  readonly serverArgs?: readonly string[]
}

export function freePort(): Promise<number> {
  return new Promise((resolve, reject) => {
    const server = createServer()
    server.once("error", reject)
    server.listen(0, "127.0.0.1", () => {
      const address = server.address()
      server.close(() => {
        if (typeof address === "object" && address !== null) resolve(address.port)
        else reject(new Error("no port was assigned"))
      })
    })
  })
}

export async function waitHealthy(url: string, abort: AbortSignal): Promise<void> {
  while (!abort.aborted) {
    try {
      const response = await fetch(`${url}/health`, { signal: abort })
      if (response.ok) return
    } catch {
      if (abort.aborted) return
    }
    try {
      await wait(100, undefined, { signal: abort })
    } catch {
      return
    }
  }
}

function inherited(names: readonly string[]): Record<string, string> {
  const kept: Record<string, string> = {}
  for (const name of names) {
    const value = process.env[name]
    if (value !== undefined) kept[name] = value
  }
  return kept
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
      const executable =
        options.executable ?? gatewayBinaryPath(repoRoot, process.env, existsSync)
      if (executable === undefined)
        throw new Error(
          "build the gateway first (cargo build -p nessa-server), or set MCP_LIVE_NESSA",
        )
      const directory = realpathSync(mkdtempSync(join(tmpdir(), "nessa-eval-gateway-")))
      const dispose = async () => rmSync(directory, { recursive: true, force: true })
      try {
        mkdirSync(join(directory, "home"))
        const port = await freePort()
        const instance = options.instance ?? "eval"
        const env = {
          ...inherited(["PATH", "TMPDIR", "RUST_LOG", "XDG_RUNTIME_DIR"]),
          HOME: join(directory, "home"),
          ANTHROPIC_API_KEY: "eval-world-placeholder",
          ...options.environment,
          NESSA_STAGE: "ci",
          NESSA_PORT: String(port),
          NESSA_DATA_DIR: directory,
          NESSA_INSTANCE: instance,
          NESSA_EVAL_CONTROL: context.controlDir,
        }
        const ownerTokenFile = join(directory, "owner.token")
        const init = context.run(
          executable,
          ["auth", "init", "--local", "--owner-token-file", ownerTokenFile],
          env,
        )
        if (init.status !== 0) throw new Error(`provisioning failed: ${init.stderr}`)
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
              graceMs: 10_000,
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
