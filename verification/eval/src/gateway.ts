import { existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs"
import { dirname, join } from "node:path"
import type { HarnessVariant, ProcessContext } from "./api.ts"
import { NO_MODEL, pointClaudeAt } from "./agents.ts"
import { repoRoot } from "./capabilities.ts"
import {
  EVAL_BUILD_COMMAND,
  freePort,
  gatewayEnvironment,
  gatewayExecutable,
  type HostEnvironment,
  appTokenOf,
  provisionOwner,
  STOP_GRACE_MS,
  keptByGateway,
  writeAgentConfig,
} from "./gateway-env.ts"
import { cells } from "./cells.ts"
import { healthRecords, waitHealthy } from "./gateway-health.ts"
import { hosted } from "./hosted.ts"
import { pair, postgres } from "./pair.ts"
import { sandbox } from "./sandbox.ts"

export type LocalGatewayOptions = {
  readonly executable?: string
  readonly instance?: string
  readonly environment?: Readonly<Record<string, string>>
  readonly serverArgs?: readonly string[]
  readonly native?: boolean
  readonly skipOwnerProvision?: boolean
  readonly host?: HostEnvironment
  readonly directory?: string
  readonly process?: string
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
      const directory = join(dirname(context.controlDir), options.directory ?? "gateway")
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
        const ownerTokenFile = options.skipOwnerProvision
          ? ""
          : provisionOwner(executable, env, directory, context.run)
        const namespace = join(
          directory,
          env.NESSA_STAGE,
          "instances",
          env.NESSA_INSTANCE,
        )
        const appTokenFile = options.skipOwnerProvision ? "" : appTokenOf(namespace)
        const configPath = join(namespace, "config.json")
        if (context.agents !== undefined && context.agents.length > 0)
          writeAgentConfig(configPath, join(directory, "workspace"), context.agents)
        if (context.agents?.some((agent) => agent.realCli && agent.kind === "claude"))
          pointClaudeAt(directory, NO_MODEL)
        if (options.native) {
          mkdirSync(namespace, { recursive: true, mode: 0o700 })
          const existing: unknown = existsSync(configPath)
            ? JSON.parse(readFileSync(configPath, "utf8"))
            : {}
          const config = typeof existing === "object" && existing !== null ? existing : {}
          writeFileSync(
            configPath,
            JSON.stringify({
              ...config,
              native: { listenAddress: "127.0.0.1:0" },
            }),
            { mode: 0o600 },
          )
        }
        const url = `http://127.0.0.1:${port}`
        return {
          gateway: { url, ownerTokenFile, appTokenFile, directory, namespace },
          records: healthRecords(url),
          command: { process: options.process ?? "gateway", executable, env },
          dispose,
          processes: [
            {
              name: options.process ?? "gateway",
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
              leaves: () => keptByGateway(directory),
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

export const gateway = { local, postgres, pair, hosted, cells, sandbox }
