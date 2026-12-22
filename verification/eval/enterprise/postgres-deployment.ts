import { randomBytes } from "node:crypto"
import {
  existsSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { repoRoot } from "../src/capabilities.ts"
import {
  fakeKmsExecutable,
  freePort,
  gatewayExecutable,
  postgresUrl,
} from "../src/gateway-env.ts"
import { nessaClient, systemProcesses, waitFor, type PersonClient } from "../src/index.ts"
import {
  jsonLine,
  kmsLaunch,
  LEASE_TTL_MS,
  replicaDns,
  replicaRole,
} from "../src/pair.ts"

const ORG_KEY = "alias/nessa-stress-org"
const CELL_KEY = "alias/nessa-stress-cell"
const STOP_GRACE_MS = 5_000
const COMMAND_TIMEOUT_MS = 60_000
const KMS_START_TIMEOUT_MS = 15_000

export type DeploymentCommandResult = {
  readonly status: number | null
  readonly text: string
}

export type DeploymentReplica = {
  readonly slot: string
  readonly port: number
  readonly url: string
  readonly pid: number
  running(): boolean
  leads(): boolean
  epoch(): number
  healthy(abort: AbortSignal): Promise<boolean>
  exited(ms: number, abort?: AbortSignal): Promise<boolean>
  exitCode(): number | null | undefined
  kill(): void
  stop(): Promise<void>
  log(): string
}

export type FakeKmsHandle = {
  readonly environment: Readonly<Record<string, string>>
  down(abort: AbortSignal): Promise<number>
  up(abort: AbortSignal): Promise<number>
  calls(abort: AbortSignal): Promise<number>
  close(): Promise<void>
}

export type PostgresDeployment = {
  readonly deployment: string
  readonly postgres: string
  readonly directory: string
  readonly ttlMs: number
  readonly kms: FakeKmsHandle
  provision(abort: AbortSignal): Promise<DeploymentCommandResult>
  emptyDataFolder(): void
  start(
    slot: string,
    abort: AbortSignal,
    extraEnv?: Readonly<Record<string, string | undefined>>,
  ): Promise<DeploymentReplica>
  leader(
    replicas: readonly DeploymentReplica[],
    abort: AbortSignal,
    timeoutMs?: number,
  ): Promise<DeploymentReplica>
  command(
    args: readonly string[],
    abort: AbortSignal,
    extraEnv?: Readonly<Record<string, string | undefined>>,
  ): Promise<DeploymentCommandResult>
  administer(
    args: readonly string[],
    abort: AbortSignal,
  ): Promise<DeploymentCommandResult>
  connect(replica: DeploymentReplica): Promise<PersonClient>
  signIn(replica: DeploymentReplica, abort: AbortSignal): Promise<number>
  sql(database: string, statement: string, abort: AbortSignal): Promise<string>
  dump(abort: AbortSignal): Promise<string>
  logs(): string
  configureClaude(agentArgv: readonly string[], model: string): void
  close(): Promise<void>
}

async function generateWorkloadIdentity(
  directory: string,
  deployment: string,
  abort: AbortSignal,
): Promise<void> {
  mkdirSync(directory, { recursive: true, mode: 0o700 })
  const processes = systemProcesses()
  const name = replicaDns(deployment)
  const env = { PATH: process.env.PATH ?? "" }
  const openssl = async (...args: string[]) => {
    const result = await processes.runUntil(
      {
        command: "openssl",
        args,
        cwd: directory,
        env,
        tag: "eval-pg-identity",
      },
      AbortSignal.any([abort, AbortSignal.timeout(15_000)]),
    )
    if (result.status !== 0) {
      throw new Error(`openssl ${args[0]} failed: ${result.stderr}`)
    }
  }
  const ec = ["-newkey", "ec", "-pkeyopt", "ec_paramgen_curve:prime256v1", "-nodes"]
  await openssl(
    "req",
    "-x509",
    ...ec,
    "-keyout",
    "ca.key",
    "-out",
    "ca.pem",
    "-days",
    "1",
    "-subj",
    "/CN=eval pair CA",
  )
  await openssl(
    "req",
    ...ec,
    "-keyout",
    "key.pem",
    "-out",
    "leaf.csr",
    "-subj",
    `/CN=${name}`,
  )
  const extFile = join(directory, "leaf.ext")
  writeFileSync(
    extFile,
    `subjectAltName=DNS:${name}\nextendedKeyUsage=serverAuth,clientAuth\nbasicConstraints=CA:FALSE\n`,
  )
  await openssl(
    "x509",
    "-req",
    "-in",
    "leaf.csr",
    "-CA",
    "ca.pem",
    "-CAkey",
    "ca.key",
    "-CAcreateserial",
    "-out",
    "cert.pem",
    "-days",
    "1",
    "-extfile",
    "leaf.ext",
  )
}

async function startFakeKms(abort: AbortSignal): Promise<FakeKmsHandle> {
  const binary = fakeKmsExecutable(process.env, repoRoot)
  if (!existsSync(binary)) {
    throw new Error(
      `nessa-fake-kms is not built (cargo build -p nessa-kms-aws --features fake --bins): ${binary}`,
    )
  }
  const processes = systemProcesses()
  const launch = kmsLaunch(binary)
  const child = processes.spawn({
    command: launch.command,
    args: launch.args,
    env: { PATH: process.env.PATH ?? "" },
    holdStdin: true,
    tag: "eval-fake-kms",
  })

  const close = async () => {
    if (child.exitStatus() === undefined && child.pid > 0) {
      processes.signalGroup(child.pid, "SIGTERM")
      let timer: ReturnType<typeof setTimeout> | undefined
      const done = await Promise.race([
        child.exited.then(() => true),
        new Promise<boolean>((resolve) => {
          timer = setTimeout(() => resolve(false), STOP_GRACE_MS)
        }),
      ])
      if (timer !== undefined) clearTimeout(timer)
      if (!done && child.exitStatus() === undefined) {
        processes.signalGroup(child.pid, "SIGKILL")
        await child.exited
      }
    }
  }

  let info: {
    readonly endpoint: string
    readonly region: string
    readonly accessKey: string
    readonly secretKey: string
  }
  try {
    const line = await waitFor(
      async () => {
        if (child.exitStatus() !== undefined) {
          throw new Error(`nessa-fake-kms exited early:\n${child.output()}`)
        }
        return jsonLine(child.output()) ?? null
      },
      (found) => found !== null,
      AbortSignal.any([abort, AbortSignal.timeout(KMS_START_TIMEOUT_MS)]),
      "nessa-fake-kms to print JSON descriptor",
    )
    info = JSON.parse(line!) as typeof info
  } catch (error) {
    await close()
    throw error
  }

  const switched = async (to: "up" | "down" | "calls", signal: AbortSignal) => {
    const answer = await fetch(`${info.endpoint}/__fake/switch`, {
      method: "POST",
      body: to,
      signal: AbortSignal.any([signal, AbortSignal.timeout(5_000)]),
    })
    if (!answer.ok) {
      throw new Error(`fake KMS answered ${answer.status} to ${to}`)
    }
    return Number(await answer.text())
  }

  return {
    environment: {
      NESSA_KMS_KEY_ID: ORG_KEY,
      NESSA_CELL_KMS_KEY_ID: CELL_KEY,
      NESSA_KMS_REGION: info.region,
      NESSA_KMS_ENDPOINT: info.endpoint,
      AWS_ACCESS_KEY_ID: info.accessKey,
      AWS_SECRET_ACCESS_KEY: info.secretKey,
    },
    down: (signal) => switched("down", signal),
    up: (signal) => switched("up", signal),
    calls: (signal) => switched("calls", signal),
    close,
  }
}

export async function startPostgresDeployment(options: {
  readonly abort: AbortSignal
  readonly extraEnv?: Readonly<Record<string, string>>
}): Promise<PostgresDeployment> {
  const postgres = postgresUrl(process.env)
  if (!postgres) {
    throw new Error("NESSA_EVAL_POSTGRES_URL / NESSA_STRESS_POSTGRES_URL is not set")
  }
  const executable = gatewayExecutable(undefined, process.env, repoRoot, "stress")
  if (!existsSync(executable)) {
    throw new Error(`build gateway first (cargo build -p nessa-server): ${executable}`)
  }

  const processes = systemProcesses()
  const deployment = `eval${randomBytes(6).toString("hex")}`
  const root = mkdtempSync(join(tmpdir(), "nessa-eval-pg-"))
  const identity = join(root, "identity")
  const data = join(root, "data")
  let kms: FakeKmsHandle | undefined
  try {
    mkdirSync(data, { mode: 0o700 })
    await generateWorkloadIdentity(identity, deployment, options.abort)
    kms = await startFakeKms(options.abort)
  } catch (error) {
    if (kms) await kms.close().catch(() => {})
    rmSync(root, { recursive: true, force: true })
    throw error
  }

  const activeKms = kms
  const baseEnv: Record<string, string> = {
    PATH: process.env.PATH ?? "",
    HOME: root,
    NESSA_STAGE: "ci",
    NESSA_INSTANCE: deployment,
    NESSA_DATA_DIR: data,
    NESSA_DEPLOYMENT_ID: deployment,
    NESSA_DEPLOYMENT_DATABASE_URL: postgres,
    NESSA_REPLICA_SLOT: "admin",
    NESSA_WORKLOAD_IDENTITY_DIR: identity,
    NESSA_LEASE_TTL_MS: LEASE_TTL_MS,
    NESSA_RELAY_LISTEN: "127.0.0.1:0",
    ...activeKms.environment,
    ...(options.extraEnv ?? {}),
  }

  const started: DeploymentReplica[] = []
  let tokenFile: string | undefined

  const mergedEnv = (
    extra?: Readonly<Record<string, string | undefined>>,
  ): Record<string, string> => {
    const out: Record<string, string> = { ...baseEnv }
    if (extra) {
      for (const [key, value] of Object.entries(extra)) {
        if (value === undefined) delete out[key]
        else out[key] = value
      }
    }
    return out
  }

  const command: PostgresDeployment["command"] = async (args, abort, extraEnv) => {
    const result = await processes.runUntil(
      {
        command: executable,
        args,
        env: mergedEnv(extraEnv),
        tag: "eval-pg-cmd",
      },
      AbortSignal.any([abort, AbortSignal.timeout(COMMAND_TIMEOUT_MS)]),
    )
    return { status: result.status, text: `${result.stdout}${result.stderr}` }
  }

  const administer: PostgresDeployment["administer"] = async (args, abort) => {
    const result = await processes.runUntil(
      {
        command: executable,
        args: ["deployment", ...args],
        env: {
          PATH: process.env.PATH ?? "",
          NESSA_DEPLOYMENT_DATABASE_URL: postgres,
          NESSA_DEPLOYMENT_ID: deployment,
        },
        tag: "eval-pg-admin",
      },
      AbortSignal.any([abort, AbortSignal.timeout(COMMAND_TIMEOUT_MS)]),
    )
    return { status: result.status, text: `${result.stdout}${result.stderr}` }
  }

  const provision: PostgresDeployment["provision"] = async (abort) => {
    tokenFile = join(identity, `owner-${randomBytes(4).toString("hex")}.token`)
    return command(["auth", "init", "--local", "--owner-token-file", tokenFile], abort)
  }

  const emptyDataFolder: PostgresDeployment["emptyDataFolder"] = () => {
    rmSync(data, { recursive: true, force: true })
    mkdirSync(data, { mode: 0o700 })
  }

  const start: PostgresDeployment["start"] = async (slot, _abort, extraEnv) => {
    const port = await freePort()
    const url = `http://127.0.0.1:${port}`
    const child = processes.spawn({
      command: executable,
      args: ["server"],
      env: mergedEnv({
        NESSA_REPLICA_SLOT: slot,
        NESSA_PORT: String(port),
        ...(extraEnv ?? {}),
      }),
      tag: `eval-pg-replica-${slot}`,
    })

    const exited = async (ms: number, abort?: AbortSignal): Promise<boolean> => {
      if (child.exitStatus() !== undefined) return true
      if (abort?.aborted) return false
      let timer: ReturnType<typeof setTimeout> | undefined
      let onAbort: (() => void) | undefined
      const done = await Promise.race([
        child.exited.then(() => true),
        new Promise<boolean>((resolve) => {
          timer = setTimeout(() => resolve(false), ms)
          if (abort) {
            onAbort = () => resolve(false)
            abort.addEventListener("abort", onAbort, { once: true })
          }
        }),
      ])
      if (timer !== undefined) clearTimeout(timer)
      if (abort && onAbort) abort.removeEventListener("abort", onAbort)
      return done
    }

    const stop = async () => {
      if (child.exitStatus() === undefined && child.pid > 0) {
        processes.signalGroup(child.pid, "SIGTERM")
        if (!(await exited(STOP_GRACE_MS)) && child.exitStatus() === undefined) {
          processes.signalGroup(child.pid, "SIGKILL")
          await exited(STOP_GRACE_MS)
        }
      }
    }

    const replica: DeploymentReplica = {
      slot,
      port,
      url,
      pid: child.pid,
      running: () => child.exitStatus() === undefined,
      leads: () => replicaRole(child.output()) === "leader",
      epoch: () => {
        const matches = [...child.output().matchAll(/epoch[=:\s]+(\d+)/g)]
        const last = matches.at(-1)?.[1]
        return last ? Number(last) : 0
      },
      healthy: async (signal) => {
        try {
          const response = await fetch(`${url}/health`, {
            signal: AbortSignal.any([signal, AbortSignal.timeout(2_000)]),
          })
          await response.body?.cancel()
          return response.ok
        } catch {
          return false
        }
      },
      exited,
      exitCode: () => child.exitStatus()?.code,
      kill: () => {
        if (child.pid > 0) processes.signalGroup(child.pid, "SIGKILL")
      },
      stop,
      log: () => child.output(),
    }
    started.push(replica)
    return replica
  }

  const leader: PostgresDeployment["leader"] = async (
    replicas,
    abort,
    timeoutMs = 60_000,
  ) => {
    const found = await waitFor(
      async () => {
        for (const replica of replicas) {
          if (replica.running() && replica.leads() && (await replica.healthy(abort))) {
            return replica
          }
        }
        return null
      },
      (elected) => elected !== null,
      AbortSignal.any([abort, AbortSignal.timeout(timeoutMs)]),
      "a replica to lead and answer /health",
    )
    return found!
  }

  const connect: PostgresDeployment["connect"] = async (replica) => {
    if (!tokenFile || !existsSync(tokenFile)) {
      throw new Error("provision() must be called before connect()")
    }
    const { NessaClient } = await nessaClient()
    const instance = `eval-pg-${replica.slot}`
    return NessaClient.connect({
      stage: "ci",
      url: replica.url.replace(/^http/, "ws"),
      role: "surface",
      surface: { kind: "panel", instance },
      client: { id: instance, version: "0.1.0", platform: "node" },
      profile: "product",
      auth: { credential: readFileSync(tokenFile, "utf8").trim() },
    })
  }

  const signIn: PostgresDeployment["signIn"] = async (replica, abort) => {
    if (!tokenFile || !existsSync(tokenFile)) {
      throw new Error("provision() must be called before signIn()")
    }
    const response = await fetch(`${replica.url}/browser/login`, {
      method: "POST",
      headers: {
        "content-type": "application/json",
        "x-nessa-browser": "1",
        origin: replica.url,
      },
      body: JSON.stringify({ token: readFileSync(tokenFile, "utf8").trim() }),
      signal: AbortSignal.any([abort, AbortSignal.timeout(10_000)]),
    })
    await response.body?.cancel()
    return response.status
  }

  const sql: PostgresDeployment["sql"] = async (database, statement, abort) => {
    const result = await processes.runUntil(
      {
        command: "psql",
        args: [database, "-v", "ON_ERROR_STOP=1", "-qAt", "-c", statement],
        env: { PATH: process.env.PATH ?? "" },
        tag: "eval-pg-sql",
      },
      AbortSignal.any([abort, AbortSignal.timeout(30_000)]),
    )
    if (result.status !== 0) {
      throw new Error(`psql failed (${result.status}): ${result.stderr}`)
    }
    return result.stdout.trim()
  }

  const dump: PostgresDeployment["dump"] = async (abort) => {
    const suffix = deployment.replaceAll("-", "_")
    const result = await processes.runUntil(
      {
        command: "pg_dump",
        args: ["--no-owner", "-n", `*_${suffix}`, postgres],
        env: { PATH: process.env.PATH ?? "" },
        tag: "eval-pg-dump",
      },
      AbortSignal.any([abort, AbortSignal.timeout(60_000)]),
    )
    if (result.status !== 0) {
      throw new Error(`pg_dump failed (${result.status}): ${result.stderr}`)
    }
    return result.stdout
  }

  const configureClaude: PostgresDeployment["configureClaude"] = (agentArgv, model) => {
    const namespace = join(data, "ci", "instances", deployment)
    mkdirSync(namespace, { recursive: true, mode: 0o700 })
    const workspace = join(root, "workspace")
    mkdirSync(workspace, { recursive: true, mode: 0o700 })
    const [commandPath, ...args] = agentArgv
    writeFileSync(
      join(namespace, "config.json"),
      JSON.stringify({
        agents: {
          workspace,
          selected: "claude",
          mcpServers: [],
          runtimes: {
            claude: {
              command: commandPath,
              stagedRuntime: [],
              args,
              model,
              toolsEnabled: true,
            },
          },
        },
      }),
      { mode: 0o600 },
    )
  }

  const close = async () => {
    try {
      for (const replica of started) {
        await replica.stop().catch(() => {})
      }
    } finally {
      try {
        await activeKms.close().catch(() => {})
      } finally {
        rmSync(root, { recursive: true, force: true })
      }
    }
  }

  return {
    deployment,
    postgres,
    directory: data,
    ttlMs: Number(LEASE_TTL_MS),
    kms: activeKms,
    provision,
    emptyDataFolder,
    start,
    leader,
    command,
    administer,
    connect,
    signIn,
    sql,
    dump,
    logs: () => started.map((replica) => replica.log()).join("\n"),
    configureClaude,
    close,
  }
}
