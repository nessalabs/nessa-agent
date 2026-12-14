import { randomBytes } from "node:crypto"
import { existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs"
import { dirname, join } from "node:path"
import type {
  Capability,
  HarnessVariant,
  PreparedHarness,
  ProcessContext,
  ProcessSpec,
  RecordSource,
  RunResult,
} from "./api.ts"
import { NotReachedError } from "./api.ts"
import { evalRoot, repoRoot } from "./capabilities.ts"
import type { LocalGatewayOptions } from "./gateway.ts"
import {
  EVAL_BUILD_COMMAND,
  fakeKmsExecutable,
  freePort,
  gatewayEnvironment,
  gatewayExecutable,
  keptByGateway,
  postgresUrl,
  STOP_GRACE_MS,
  writeAgentConfig,
} from "./gateway-env.ts"
import { healthRecords, waitHealthy } from "./gateway-health.ts"
import { EVAL_LOG_VARIABLE } from "./process.ts"
import { realTimer } from "./time.ts"

export const TERM_ENDED_EXIT = 75
export const REPLICA_PROCESS = "replica-"
export const LEASE_RECORD = "deployment.lease"
export const LEASE_TTL_MS = "1500"
const ORG_KEY = "alias/nessa-stress-org"
const CELL_KEY = "alias/nessa-stress-cell"

const SHARED: readonly Capability[] = [
  "world.local",
  "records.read",
  "fault.kill",
  "clock.real",
]

export type ReplicaRole = "leader" | "standby" | "stopping" | "unknown"

const STOPPING =
  /the lease expired before it was renewed \([^)]+\); stopping|replica [^\s]+ now holds the lease; stopping|the deployment lease is no longer held; stopping/g
const LEADING = /leading the deployment(?!; stopping)/g
const STANDING = /standing by: relaying sockets to the leader/g

function lastAt(log: string, pattern: RegExp): number {
  return [...log.matchAll(pattern)].at(-1)?.index ?? -1
}

export function replicaRole(log: string): ReplicaRole {
  const stopping = lastAt(log, STOPPING)
  const leading = lastAt(log, LEADING)
  const standing = lastAt(log, STANDING)
  const latest = Math.max(stopping, leading, standing)
  if (latest < 0) return "unknown"
  if (latest === stopping) return "stopping"
  if (latest === leading) return "leader"
  return "standby"
}

export const replicaProcess = (slot: string) => `${REPLICA_PROCESS}${slot}`

export type Lease = {
  readonly epoch: number
  readonly slot: string | null
  readonly held: boolean
}

const SCHEMA_NAME_LIMIT = 63

export function leaseTable(deployment: string): string {
  const schema = `d_${deployment.replaceAll("-", "_")}`
  if (schema.length > SCHEMA_NAME_LIMIT || !/^[a-z0-9_]+$/.test(schema))
    throw new Error(`deployment id ${deployment} does not name its schema directly`)
  return `"${schema}".deployment_lease`
}

export function leaseQuery(deployment: string): string {
  return `SELECT epoch, coalesce(slot, ''), deadline >= clock_timestamp() FROM ${leaseTable(deployment)}`
}

export function leaseRow(output: string): Lease | undefined {
  const line = output.trim()
  if (line === "") return undefined
  const [epoch, slot, held, ...rest] = line.split("|")
  if (rest.length > 0 || !/^\d+$/.test(epoch ?? "") || (held !== "t" && held !== "f"))
    throw new Error(`the deployment lease row reads ${JSON.stringify(line)}`)
  return {
    epoch: Number(epoch),
    slot: slot === "" ? null : (slot ?? null),
    held: held === "t",
  }
}

const LEASE_LOOK_MS = 5_000

export async function readLease(
  runUntil: ProcessContext["runUntil"],
  database: string,
  deployment: string,
  path: string,
): Promise<Lease | undefined> {
  const result = await runUntil(
    "psql",
    [database, "-XAtq", "-F", "|", "-v", "ON_ERROR_STOP=1", "-c", leaseQuery(deployment)],
    { PATH: path, PGCONNECT_TIMEOUT: "3" },
    AbortSignal.timeout(LEASE_LOOK_MS),
  )
  if (result.status === 0) return leaseRow(result.stdout)
  if (/relation .* does not exist|schema .* does not exist/.test(result.stderr))
    return undefined
  throw new Error(
    `could not read the deployment lease within ${LEASE_LOOK_MS} ms: ${result.stderr || result.stdout || `psql ended ${result.status}`}`,
  )
}

export function leaseGuard(
  lease: () => Promise<Lease | undefined>,
): (process: string) => Promise<(() => Promise<void>) | undefined> {
  return async (process) => {
    if (!process.startsWith(REPLICA_PROCESS)) return undefined
    const slot = process.slice(REPLICA_PROCESS.length)
    const at = await lease()
    if (at === undefined)
      throw new Error(`${process} cannot be paused before the deployment has a lease row`)
    if (!at.held || at.slot !== slot) return undefined
    return async () => {
      const now = await lease()
      if (now === undefined || now.epoch <= at.epoch)
        throw new Error(
          `${process} held the lease at epoch ${at.epoch} when it was paused; it may resume only once another replica took the lease past that epoch, since a pause counts as losing it`,
        )
    }
  }
}

export async function waitForLeaseHolder(
  lease: () => Promise<Lease | undefined>,
  roles: () => readonly { readonly slot: string; readonly role: ReplicaRole }[],
  abort: AbortSignal,
): Promise<void> {
  const timer = realTimer()
  while (!abort.aborted) {
    const now = await lease()
    const believers = roles().filter((each) => each.role === "leader")
    if (now?.held === true && believers.length === 1 && believers[0]?.slot === now.slot)
      return
    await timer.sleep(20, abort)
  }
}

export function replicaDns(deployment: string): string {
  return `${deployment}.replicas.nessa.internal`
}

export function upstreamOf(database: string): { host: string; port: number } {
  const url = new URL(database)
  return { host: url.hostname, port: url.port === "" ? 5432 : Number(url.port) }
}

export function databaseUrl(base: string, port: number): string {
  const url = new URL(base)
  url.hostname = "127.0.0.1"
  url.port = String(port)
  return url.toString()
}

export function kmsLaunch(binary: string): { command: string; args: readonly string[] } {
  return { command: binary, args: ["--key", ORG_KEY, "--key", CELL_KEY] }
}

export function sourcedLaunch(
  envFile: string,
  executable: string,
  args: readonly string[],
): { command: string; args: readonly string[] } {
  return {
    command: "sh",
    args: [
      "-c",
      'set -a; . "$1"; set +a; shift; exec "$@"',
      "sh",
      envFile,
      executable,
      ...args,
    ],
  }
}

export function jsonLine(output: string): string | undefined {
  const end = output.lastIndexOf("\n")
  if (end < 0) return undefined
  return output
    .slice(0, end)
    .split("\n")
    .find((entry) => entry.startsWith("{"))
}

export function kmsEnvironment(line: string): string {
  const parsed: unknown = JSON.parse(line)
  if (typeof parsed !== "object" || parsed === null)
    throw new Error("the fake KMS printed no endpoint")
  const token = (name: string) => {
    if (!Object.hasOwn(parsed, name)) throw new Error(`the fake KMS printed no ${name}`)
    const value = (parsed as Record<string, unknown>)[name]
    if (typeof value !== "string" || !/^[\w./:@-]+$/.test(value))
      throw new Error(`${name} from the fake KMS is not a single token`)
    return value
  }
  return [
    `NESSA_KMS_KEY_ID=${ORG_KEY}`,
    `NESSA_CELL_KMS_KEY_ID=${CELL_KEY}`,
    `NESSA_KMS_REGION=${token("region")}`,
    `NESSA_KMS_ENDPOINT=${token("endpoint")}`,
    `AWS_ACCESS_KEY_ID=${token("accessKey")}`,
    `AWS_SECRET_ACCESS_KEY=${token("secretKey")}`,
    "",
  ].join("\n")
}

export function authEnvironment(
  base: Readonly<Record<string, string>>,
  deployment: Readonly<Record<string, string>>,
  database: string,
  kmsLine: string,
): Record<string, string> {
  const kms: Record<string, string> = {}
  for (const entry of kmsEnvironment(kmsLine).split("\n")) {
    if (entry === "") continue
    const split = entry.indexOf("=")
    kms[entry.slice(0, split)] = entry.slice(split + 1)
  }
  return {
    ...base,
    ...deployment,
    ...kms,
    NESSA_REPLICA_SLOT: "a",
    NESSA_DEPLOYMENT_DATABASE_URL: database,
  }
}

function ran(result: RunResult, what: string) {
  if (result.status !== 0) throw new Error(`${what} failed: ${result.stderr}`)
}

export function writeWorkloadIdentity(
  directory: string,
  deployment: string,
  run: ProcessContext["run"],
  path: string,
) {
  mkdirSync(directory, { recursive: true, mode: 0o700 })
  const name = replicaDns(deployment)
  const env = { PATH: path }
  const openssl = (...args: string[]) =>
    ran(
      run(
        "sh",
        ["-c", 'cd "$1" && shift && exec "$@"', "sh", directory, "openssl", ...args],
        env,
      ),
      `openssl ${args[0]}`,
    )
  const ec = ["-newkey", "ec", "-pkeyopt", "ec_paramgen_curve:prime256v1", "-nodes"]
  openssl(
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
  openssl("req", ...ec, "-keyout", "key.pem", "-out", "leaf.csr", "-subj", `/CN=${name}`)
  writeFileSync(
    join(directory, "leaf.ext"),
    `subjectAltName=DNS:${name}\nextendedKeyUsage=serverAuth,clientAuth\nbasicConstraints=CA:FALSE\n`,
  )
  openssl(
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

async function shown(child: { output(): string }, text: string, abort: AbortSignal) {
  const timer = realTimer()
  while (!abort.aborted && !child.output().includes(text)) await timer.sleep(20, abort)
}

type ReplicaLog = {
  readonly slot: string
  readonly url: string
  readonly logFile: string
  readonly storePort?: number
}

function pairRecords(
  primary: string,
  replicas: readonly ReplicaLog[],
  lease: () => Promise<Lease | undefined>,
): RecordSource {
  const health = healthRecords(primary)
  return {
    records: ["gateway.health", "pair.replicas", LEASE_RECORD],
    async rows(record) {
      if (record === "gateway.health") return health.rows(record)
      if (record === LEASE_RECORD) {
        const now = await lease()
        return now === undefined ? [] : [{ record, key: [1], value: now }]
      }
      if (record !== "pair.replicas") return []
      const serving = await Promise.all(replicas.map((replica) => answers(replica.url)))
      return replicas.map((replica, index) => {
        const log = readLog(replica.logFile)
        return {
          record,
          key: [replica.slot],
          value: {
            slot: replica.slot,
            url: replica.url,
            process: replicaProcess(replica.slot),
            role: replicaRole(log),
            serving: serving[index],
            ...(replica.storePort === undefined ? {} : { storePort: replica.storePort }),
          },
        }
      })
    },
  }
}

const SERVING_LOOK_MS = 1_000

async function answers(url: string): Promise<boolean> {
  try {
    const response = await fetch(`${url}/health`, {
      signal: AbortSignal.timeout(SERVING_LOOK_MS),
    })
    await response.body?.cancel()
    return response.ok
  } catch {
    return false
  }
}

function readLog(path: string): string {
  try {
    return readFileSync(path, "utf8")
  } catch {
    return ""
  }
}

function deploymentId(): string {
  return `eval${randomBytes(6).toString("hex")}`
}

function postgres(options: LocalGatewayOptions = {}): HarnessVariant {
  return harness("postgres", ["a"], options)
}

function pair(options: LocalGatewayOptions = {}): HarnessVariant {
  return harness("pair", ["a", "b"], options)
}

function harness(
  kind: "postgres" | "pair",
  slots: readonly string[],
  options: LocalGatewayOptions,
): HarnessVariant {
  const provides: Capability[] =
    kind === "pair"
      ? ["world.pair", "world.postgres", "fault.partition", ...SHARED]
      : ["world.postgres", ...SHARED]
  return {
    name: kind,
    provides,
    capabilities: {
      hasPage: false,
      hasSimClock: false,
      needsRoot: false,
      hasPostgres: true,
    },
    prepare: (context) => prepare(context, slots, options),
  }
}

async function prepare(
  context: ProcessContext,
  slots: readonly string[],
  options: LocalGatewayOptions,
): Promise<PreparedHarness> {
  const host = options.host ?? process.env
  const database = postgresUrl(host)
  if (database === undefined) throw new NotReachedError(["world.postgres"])
  const executable = gatewayExecutable(options.executable, host, repoRoot, context.build)
  if (!existsSync(executable))
    throw new Error(
      context.build === "eval"
        ? `build the eval binary first (${EVAL_BUILD_COMMAND}), or set NESSA_EVAL_BINARY`
        : "build the gateway first (cargo build -p nessa-server), or set MCP_LIVE_NESSA",
    )
  const kmsBinary = fakeKmsExecutable(host, repoRoot)
  if (!existsSync(kmsBinary))
    throw new Error(
      `no fake KMS at ${kmsBinary} (cargo build -p nessa-kms-aws --features fake --bin nessa-fake-kms)`,
    )
  const root = dirname(context.controlDir)
  const directory = join(root, "gateway")
  const identity = join(root, "identity")
  const envFile = join(root, "kms.env")
  mkdirSync(directory, { mode: 0o700 })
  const dispose = async () => {
    rmSync(directory, { recursive: true, force: true })
    rmSync(identity, { recursive: true, force: true })
  }
  try {
    const deployment = deploymentId()
    writeWorkloadIdentity(identity, deployment, context.run, host.PATH ?? "")
    const upstream = upstreamOf(database)
    const throughLink = slots.length > 1
    const linked = await Promise.all(
      slots.map(async (slot) => ({
        slot,
        http: await freePort(),
        store: throughLink ? await freePort() : undefined,
      })),
    )
    const first = linked[0] as { slot: string; http: number; store: number | undefined }
    const base = gatewayEnvironment(
      {
        environment: {
          ...options.environment,
          NESSA_EVAL_CONTROL: context.controlDir,
        },
        port: first.http,
        instance: options.instance ?? "eval",
      },
      directory,
      host,
    )
    const deploymentEnv = {
      NESSA_DEPLOYMENT_ID: deployment,
      NESSA_WORKLOAD_IDENTITY_DIR: identity,
      NESSA_LEASE_TTL_MS: LEASE_TTL_MS,
      NESSA_RELAY_LISTEN: "127.0.0.1:0",
    }
    const ownerTokenFile = join(directory, "owner.token")
    const namespace = join(directory, base.NESSA_STAGE, "instances", base.NESSA_INSTANCE)
    const appTokenFile = join(namespace, "auth", "surfaces", "nessa-panel.token")
    if (context.agents !== undefined && context.agents.length > 0)
      writeAgentConfig(
        join(namespace, "config.json"),
        join(directory, "workspace"),
        context.agents,
      )
    const replicas: ReplicaLog[] = linked.map((slot) => ({
      slot: slot.slot,
      url: `http://127.0.0.1:${slot.http}`,
      logFile: join(root, `replica-${slot.slot}.log`),
      ...(slot.store === undefined ? {} : { storePort: slot.store }),
    }))
    const serverArgs = [
      "server",
      ...(context.webWindow === undefined ? [] : ["--web", context.webWindow]),
      ...(options.serverArgs ?? []),
    ]
    const kms = kmsLaunch(kmsBinary)
    const processes: ProcessSpec[] = [
      {
        name: "kms",
        needs: [],
        command: kms.command,
        args: kms.args,
        env: { PATH: host.PATH ?? "" },
        holdStdin: true,
        startTimeoutMs: 60_000,
        graceMs: STOP_GRACE_MS,
        ready: async (child, abort) => {
          const timer = realTimer()
          while (!abort.aborted) {
            const line = jsonLine(child.output())
            if (line !== undefined) {
              writeFileSync(envFile, kmsEnvironment(line))
              const init = context.run(
                executable,
                ["auth", "init", "--local", "--owner-token-file", ownerTokenFile],
                authEnvironment(base, deploymentEnv, database, line),
              )
              if (init.status !== 0)
                throw new Error(`provisioning failed: ${init.stderr}`)
              return
            }
            await timer.sleep(20, abort)
          }
        },
      },
    ]
    if (throughLink)
      for (const slot of linked)
        processes.push(
          linkProcess(slot.slot, requirePort(slot.store), upstream, host.PATH ?? ""),
        )
    const lastSlot = linked[linked.length - 1]?.slot
    const lease = () => readLease(context.runUntil, database, deployment, host.PATH ?? "")
    for (const slot of linked) {
      const log = replicas.find((replica) => replica.slot === slot.slot) as ReplicaLog
      const stored =
        slot.store === undefined ? database : databaseUrl(database, slot.store)
      const env = {
        ...base,
        ...deploymentEnv,
        NESSA_PORT: String(slot.http),
        NESSA_REPLICA_SLOT: slot.slot,
        NESSA_DEPLOYMENT_DATABASE_URL: stored,
        [EVAL_LOG_VARIABLE]: log.logFile,
      }
      const launch = sourcedLaunch(envFile, executable, serverArgs)
      const needs = ["kms", ...(throughLink ? [`link-${slot.slot}`] : [])]
      processes.push({
        name: slots.length === 1 ? "gateway" : replicaProcess(slot.slot),
        needs,
        command: launch.command,
        args: launch.args,
        env,
        startTimeoutMs: 90_000,
        acknowledges: context.build === "eval",
        graceMs: STOP_GRACE_MS,
        plannedCodes: [TERM_ENDED_EXIT],
        leaves: () => keptByGateway(directory),
        ready: async (_child, abort) => {
          await waitHealthy(log.url, abort)
          if (!throughLink || slot.slot !== lastSlot) return
          await waitForLeaseHolder(
            lease,
            () =>
              replicas.map((replica) => ({
                slot: replica.slot,
                role: replicaRole(readLog(replica.logFile)),
              })),
            abort,
          )
        },
      })
    }
    const primary = replicas[0] as ReplicaLog
    const primaryName = slots.length === 1 ? "gateway" : replicaProcess(primary.slot)
    const primaryEnv = processes.find((spec) => spec.name === primaryName)?.env
    const oneShot =
      primaryEnv === undefined
        ? undefined
        : Object.fromEntries(
            Object.entries(primaryEnv).filter(([name]) => name !== EVAL_LOG_VARIABLE),
          )
    return {
      gateway: {
        url: primary.url,
        ownerTokenFile,
        appTokenFile,
        directory,
        namespace,
        ...(slots.length === 1
          ? {}
          : {
              replicas: Object.fromEntries(
                replicas.map((replica) => [replica.slot, replica.url]),
              ),
            }),
      },
      records:
        slots.length === 1
          ? healthRecords(primary.url)
          : pairRecords(primary.url, replicas, lease),
      ...(throughLink ? { pausing: leaseGuard(lease) } : {}),
      command:
        oneShot === undefined
          ? undefined
          : {
              process: primaryName,
              executable,
              env: { ...oneShot, NESSA_DEPLOYMENT_DATABASE_URL: database },
            },
      dispose,
      processes,
    }
  } catch (error) {
    await dispose()
    throw error
  }
}

function requirePort(port: number | undefined): number {
  if (port === undefined) throw new Error("a pair replica has no store link")
  return port
}

function linkProcess(
  slot: string,
  port: number,
  upstream: { host: string; port: number },
  path: string,
): ProcessSpec {
  return {
    name: `link-${slot}`,
    needs: [],
    command: process.execPath,
    args: [
      join(evalRoot, "src/store-link.ts"),
      String(port),
      upstream.host,
      String(upstream.port),
    ],
    env: { PATH: path },
    startTimeoutMs: 30_000,
    graceMs: STOP_GRACE_MS,
    ready: (child, abort) => shown(child, "listening", abort),
  }
}

export { pair, postgres }
