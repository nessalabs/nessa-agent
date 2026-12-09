import { existsSync, mkdirSync, rmSync, writeFileSync } from "node:fs"
import { dirname, join } from "node:path"
import type { HarnessVariant, ProcessContext, RecordRow, RecordSource } from "./api.ts"
import { repoRoot } from "./capabilities.ts"
import type { LocalGatewayOptions } from "./gateway.ts"
import {
  appTokenOf,
  EVAL_BUILD_COMMAND,
  freePort,
  gatewayExecutable,
  keptByGateway,
  signedOutEnvironment,
  writeAgentConfig,
} from "./gateway-env.ts"
import { healthRecords, waitHealthy } from "./gateway-health.ts"
import { mergeRecordSources } from "./records.ts"

export const CELL_TENANCY_RECORD = "cell.tenancy"
const TENANCY_LOOK_MS = 5_000
const CELL_STOP_GRACE_MS = 30_000
const DEPLOYMENT_NAME = /^[a-z][a-z0-9-]{0,31}$/

export type CellGatewayOptions = LocalGatewayOptions & {
  readonly cellId?: string
  readonly deployments?: readonly string[]
}

export type CellTenancyRow = {
  readonly deployment: string
  readonly organization: string
  readonly state: string
  readonly placementEpoch: number
  readonly revision: number
}

export const cellHostOf = (deployment: string) => `${deployment}.cell.test`

export const cellOriginOf = (deployment: string) => `https://${cellHostOf(deployment)}`

export function parseTenancyRows(output: string): readonly CellTenancyRow[] {
  const rows: CellTenancyRow[] = []
  for (const line of output.split("\n")) {
    const trimmed = line.trim()
    if (!trimmed.includes(" organization=")) continue
    const [deployment, ...parts] = trimmed.split(/\s+/)
    const fields: Record<string, string> = {}
    for (const part of parts) {
      const split = part.indexOf("=")
      if (split > 0) fields[part.slice(0, split)] = part.slice(split + 1)
    }
    rows.push({
      deployment,
      organization: Object.hasOwn(fields, "organization") ? fields.organization : "",
      state: Object.hasOwn(fields, "state") ? fields.state : "",
      placementEpoch: Object.hasOwn(fields, "placement-epoch")
        ? Number(fields["placement-epoch"])
        : 0,
      revision: Object.hasOwn(fields, "revision") ? Number(fields.revision) : 0,
    })
  }
  return rows.sort((a, b) => a.deployment.localeCompare(b.deployment))
}

export function cellRecords(
  url: string,
  executable: string,
  env: Readonly<Record<string, string>>,
  runUntil: ProcessContext["runUntil"],
): RecordSource {
  const tenancySource: RecordSource = {
    records: [CELL_TENANCY_RECORD],
    async rows(record): Promise<readonly RecordRow[]> {
      if (record !== CELL_TENANCY_RECORD) return []
      const result = await runUntil(
        executable,
        ["cell", "tenancy", "list"],
        env,
        AbortSignal.timeout(TENANCY_LOOK_MS),
      )
      if (result.status !== 0)
        throw new Error(
          `cell tenancy list failed (${result.status ?? "no status"}): ${result.stderr.trim()}`,
        )
      return parseTenancyRows(result.stdout).map((row) => ({
        record: CELL_TENANCY_RECORD,
        key: [row.deployment],
        value: row,
      }))
    },
  }
  return mergeRecordSources([healthRecords(url), tenancySource])
}

export function cells(options: CellGatewayOptions = {}): HarnessVariant {
  return {
    name: "cells",
    provides: ["world.cells", "world.local", "records.read", "fault.kill", "clock.real"],
    capabilities: {
      hasPage: false,
      hasSimClock: false,
      needsRoot: false,
      hasPostgres: false,
    },
    async prepare(context: ProcessContext) {
      const host = options.host ?? process.env
      const deployments = options.deployments ?? ["alpha", "beta"]
      if (deployments.length === 0)
        throw new Error("a cell world requires at least one deployment")
      for (const deployment of deployments)
        if (!DEPLOYMENT_NAME.test(deployment))
          throw new Error(
            `invalid cell deployment name ${JSON.stringify(deployment)}: use lowercase letters, digits and dashes`,
          )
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
      const directory = join(dirname(context.controlDir), "cell")
      mkdirSync(directory, { mode: 0o700 })
      const dispose = async () => rmSync(directory, { recursive: true, force: true })
      try {
        const settings = join(directory, "deployments")
        const store = join(directory, "store")
        const home = join(directory, "home")
        for (const made of [settings, store, home]) mkdirSync(made, { mode: 0o700 })
        const port = await freePort()
        const baseEnv = signedOutEnvironment(directory, host)
        const env: Record<string, string> = {
          ...baseEnv,
          ...options.environment,
          NESSA_EVAL_CONTROL: context.controlDir,
          NESSA_CELL_ID: options.cellId ?? "eval-cell",
          NESSA_CELL_TENANCY_FILE: join(store, "tenancy.sqlite"),
          NESSA_CELL_LISTEN: `127.0.0.1:${port}`,
          NESSA_CELL_DEPLOYMENTS: settings,
          NESSA_CELL_SOCKETS: join(directory, "s"),
          NESSA_CELL_GATEWAY: executable,
        }
        let firstToken = ""
        let firstNamespace = ""
        for (const deployment of deployments) {
          const dataDir = join(directory, deployment)
          mkdirSync(dataDir, { mode: 0o700 })
          const ownEnv: Record<string, string> = {
            ...baseEnv,
            NESSA_STAGE: "ci",
            NESSA_DATA_DIR: dataDir,
            NESSA_INSTANCE: deployment,
          }
          const tokenFile = join(directory, `${deployment}.token`)
          const init = context.run(
            executable,
            ["auth", "init", "--local", "--owner-token-file", tokenFile],
            ownEnv,
          )
          if (init.status !== 0)
            throw new Error(
              `provisioning cell deployment ${deployment} failed: ${init.stderr}`,
            )
          const namespace = join(dataDir, "ci", "instances", deployment)
          if (context.agents !== undefined && context.agents.length > 0)
            writeAgentConfig(
              join(namespace, "config.json"),
              join(dataDir, "workspace"),
              context.agents,
              repoRoot,
            )
          const envLines = Object.entries({
            NESSA_STAGE: "ci",
            NESSA_DATA_DIR: dataDir,
            NESSA_INSTANCE: deployment,
            NESSA_PUBLIC_ORIGIN: cellOriginOf(deployment),
            ...(context.build === "eval"
              ? { NESSA_EVAL_CONTROL: context.controlDir }
              : {}),
          })
            .map(([key, value]) => `${key}=${value}\n`)
            .join("")
          writeFileSync(join(settings, `${deployment}.env`), envLines, { mode: 0o600 })
          if (firstToken === "") {
            firstToken = tokenFile
            firstNamespace = namespace
          }
        }
        const appTokenFile = appTokenOf(firstNamespace)
        const url = `http://127.0.0.1:${port}`
        return {
          gateway: {
            url,
            ownerTokenFile: firstToken,
            appTokenFile,
            directory,
            namespace: firstNamespace,
          },
          records: cellRecords(url, executable, env, context.runUntil),
          command: { process: "gateway", executable, env },
          dispose,
          processes: [
            {
              name: "gateway",
              needs: [],
              command: executable,
              args: ["cell", "serve", ...(options.serverArgs ?? [])],
              env,
              startTimeoutMs: 60_000,
              acknowledges: false,
              graceMs: CELL_STOP_GRACE_MS,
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
