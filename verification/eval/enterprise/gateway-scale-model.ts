import { resolve } from "node:path"

export type ScaleEnv = Readonly<Record<string, string | undefined>>

export type ScaleConfig = {
  readonly conversations: number
  readonly sockets: number
  readonly rounds: number
  readonly holdSeconds: number
  readonly p99Ms: number
  readonly idleSeconds: number
  readonly concurrency: number
  readonly turnTimeoutMs: number
  readonly outDir?: string
  readonly gatewayBinary?: string
  readonly agentBinary?: string
  readonly help: boolean
}

export type LatencySummary = {
  readonly count: number
  readonly min: number
  readonly p50: number
  readonly p95: number
  readonly p99: number
  readonly max: number
  readonly mean: number
}

export type ProcStatusSample = {
  readonly rssBytes: number
  readonly threads: number
}

export type ProcStatSample = {
  readonly pid: number
  readonly ppid: number
  readonly comm: string
}

export type ResourceSnapshot = {
  readonly atMs: number
  readonly gatewayAlive: boolean
  readonly gatewayRssBytes: number | null
  readonly gatewayThreads: number | null
  readonly gatewayFds: number | null
  readonly agentProcesses: number | null
  readonly agentsRssBytes: number | null
}

export type ResourceSummary = {
  readonly sampleCount: number
  readonly gatewayPeakRssBytes: number | null
  readonly gatewayPeakThreads: number | null
  readonly gatewayPeakFds: number | null
  readonly peakAgentProcesses: number | null
  readonly minAgentProcesses: number | null
  readonly peakAgentsRssBytes: number | null
}

export type AchievedCounts = {
  readonly sockets: number
  readonly conversations: number
  readonly rounds: number
  readonly turns: number
  readonly minListedConversations: number
}

export type ParkResumeResult = {
  readonly enabled: boolean
  readonly idleSeconds: number
  readonly measurementAvailable: boolean
  readonly parkedAll: boolean
  readonly parkDurationMs: number
  readonly remainingAgents: number | null
  readonly resumedTurns: number
  readonly resumeLatencyMs: LatencySummary
}

export type ScaleVerdict = {
  readonly ok: boolean
  readonly reasons: readonly string[]
}

export const DEFAULT_SCALE_CONFIG = {
  conversations: 200,
  sockets: 50,
  rounds: 2,
  holdSeconds: 5,
  p99Ms: 0,
  idleSeconds: 0,
  concurrency: 64,
  turnTimeoutMs: 120_000,
} as const

function parseInteger(raw: string, label: string, min: number): number {
  if (!/^\d+$/.test(raw.trim())) {
    throw new Error(`${label} must be an integer >= ${min}, got ${JSON.stringify(raw)}`)
  }
  const value = Number.parseInt(raw.trim(), 10)
  if (!Number.isSafeInteger(value) || value < min) {
    throw new Error(`${label} must be an integer >= ${min}, got ${JSON.stringify(raw)}`)
  }
  return value
}

function parseNonNegativeNumber(raw: string, label: string): number {
  const trimmed = raw.trim()
  if (trimmed === "" || !/^\d+(?:\.\d+)?$/.test(trimmed)) {
    throw new Error(`${label} must be a non-negative number, got ${JSON.stringify(raw)}`)
  }
  const value = Number.parseFloat(trimmed)
  if (!Number.isFinite(value) || value < 0) {
    throw new Error(`${label} must be a non-negative number, got ${JSON.stringify(raw)}`)
  }
  return value
}

function envValue(env: ScaleEnv, name: string): string | undefined {
  if (!Object.hasOwn(env, name)) return undefined
  const value = env[name]
  return value === undefined || value.trim() === "" ? undefined : value
}

function takeFlagValue(argv: readonly string[], index: number, flag: string): string {
  const next = argv[index + 1]
  if (next === undefined) {
    throw new Error(`${flag} requires a value`)
  }
  return next
}

export function parseScaleConfig(argv: readonly string[], env: ScaleEnv): ScaleConfig {
  let conversations =
    envValue(env, "NESSA_SCALE_CONVERSATIONS") !== undefined
      ? parseInteger(
          envValue(env, "NESSA_SCALE_CONVERSATIONS")!,
          "NESSA_SCALE_CONVERSATIONS",
          1,
        )
      : DEFAULT_SCALE_CONFIG.conversations
  let sockets =
    envValue(env, "NESSA_SCALE_SOCKETS") !== undefined
      ? parseInteger(envValue(env, "NESSA_SCALE_SOCKETS")!, "NESSA_SCALE_SOCKETS", 1)
      : DEFAULT_SCALE_CONFIG.sockets
  let rounds =
    envValue(env, "NESSA_SCALE_ROUNDS") !== undefined
      ? parseInteger(envValue(env, "NESSA_SCALE_ROUNDS")!, "NESSA_SCALE_ROUNDS", 1)
      : DEFAULT_SCALE_CONFIG.rounds
  let holdSeconds =
    envValue(env, "NESSA_SCALE_HOLD_SECONDS") !== undefined
      ? parseNonNegativeNumber(
          envValue(env, "NESSA_SCALE_HOLD_SECONDS")!,
          "NESSA_SCALE_HOLD_SECONDS",
        )
      : DEFAULT_SCALE_CONFIG.holdSeconds
  let p99Ms =
    envValue(env, "NESSA_SCALE_P99_MS") !== undefined
      ? parseNonNegativeNumber(envValue(env, "NESSA_SCALE_P99_MS")!, "NESSA_SCALE_P99_MS")
      : DEFAULT_SCALE_CONFIG.p99Ms
  let idleSeconds =
    envValue(env, "NESSA_SCALE_IDLE_SECONDS") !== undefined
      ? parseInteger(
          envValue(env, "NESSA_SCALE_IDLE_SECONDS")!,
          "NESSA_SCALE_IDLE_SECONDS",
          0,
        )
      : DEFAULT_SCALE_CONFIG.idleSeconds
  let concurrency =
    envValue(env, "NESSA_SCALE_CONCURRENCY") !== undefined
      ? parseInteger(
          envValue(env, "NESSA_SCALE_CONCURRENCY")!,
          "NESSA_SCALE_CONCURRENCY",
          1,
        )
      : DEFAULT_SCALE_CONFIG.concurrency
  let turnTimeoutMs =
    envValue(env, "NESSA_SCALE_TURN_TIMEOUT_MS") !== undefined
      ? parseInteger(
          envValue(env, "NESSA_SCALE_TURN_TIMEOUT_MS")!,
          "NESSA_SCALE_TURN_TIMEOUT_MS",
          1000,
        )
      : DEFAULT_SCALE_CONFIG.turnTimeoutMs
  let outDir = envValue(env, "NESSA_SCALE_OUT") ?? envValue(env, "SCALE_EVIDENCE")
  let gatewayBinary = envValue(env, "NESSA_SCALE_GATEWAY")
  let agentBinary = envValue(env, "NESSA_SCALE_AGENT")
  let help = false

  for (let index = 0; index < argv.length; index += 1) {
    const arg = argv[index]!
    if (arg === "--") continue
    if (arg === "--help" || arg === "-h") {
      help = true
      continue
    }
    if (arg === "--conversations") {
      conversations = parseInteger(takeFlagValue(argv, index, arg), "--conversations", 1)
      index += 1
      continue
    }
    if (arg === "--sockets") {
      sockets = parseInteger(takeFlagValue(argv, index, arg), "--sockets", 1)
      index += 1
      continue
    }
    if (arg === "--rounds") {
      rounds = parseInteger(takeFlagValue(argv, index, arg), "--rounds", 1)
      index += 1
      continue
    }
    if (arg === "--hold-seconds") {
      holdSeconds = parseNonNegativeNumber(
        takeFlagValue(argv, index, arg),
        "--hold-seconds",
      )
      index += 1
      continue
    }
    if (arg === "--p99-ms") {
      p99Ms = parseNonNegativeNumber(takeFlagValue(argv, index, arg), "--p99-ms")
      index += 1
      continue
    }
    if (arg === "--idle-seconds") {
      idleSeconds = parseInteger(takeFlagValue(argv, index, arg), "--idle-seconds", 0)
      index += 1
      continue
    }
    if (arg === "--concurrency") {
      concurrency = parseInteger(takeFlagValue(argv, index, arg), "--concurrency", 1)
      index += 1
      continue
    }
    if (arg === "--turn-timeout-ms") {
      turnTimeoutMs = parseInteger(
        takeFlagValue(argv, index, arg),
        "--turn-timeout-ms",
        1000,
      )
      index += 1
      continue
    }
    if (arg === "--out" || arg === "--evidence") {
      outDir = takeFlagValue(argv, index, arg)
      index += 1
      continue
    }
    if (arg === "--gateway") {
      gatewayBinary = takeFlagValue(argv, index, arg)
      index += 1
      continue
    }
    if (arg === "--agent") {
      agentBinary = takeFlagValue(argv, index, arg)
      index += 1
      continue
    }
    throw new Error(`unknown flag ${JSON.stringify(arg)}`)
  }

  return {
    conversations,
    sockets,
    rounds,
    holdSeconds,
    p99Ms,
    idleSeconds,
    concurrency,
    turnTimeoutMs,
    outDir,
    gatewayBinary,
    agentBinary,
    help,
  }
}

function roundMs(value: number): number {
  return Math.round(value * 100) / 100
}

export function percentile(sorted: readonly number[], rank: number): number {
  if (sorted.length === 0) return 0
  const index = Math.min(
    sorted.length - 1,
    Math.max(0, Math.ceil((rank / 100) * sorted.length) - 1),
  )
  return sorted[index]!
}

export function summarizeLatencies(samplesMs: readonly number[]): LatencySummary {
  if (samplesMs.length === 0) {
    return { count: 0, min: 0, p50: 0, p95: 0, p99: 0, max: 0, mean: 0 }
  }
  const sorted = [...samplesMs].sort((left, right) => left - right)
  let total = 0
  for (const sample of sorted) total += sample
  return {
    count: sorted.length,
    min: roundMs(sorted[0]!),
    p50: roundMs(percentile(sorted, 50)),
    p95: roundMs(percentile(sorted, 95)),
    p99: roundMs(percentile(sorted, 99)),
    max: roundMs(sorted[sorted.length - 1]!),
    mean: roundMs(total / sorted.length),
  }
}

export function parseProcStatus(content: string): ProcStatusSample | null {
  const rssMatch = /^VmRSS:\s+(\d+)\s+kB$/m.exec(content)
  const threadsMatch = /^Threads:\s+(\d+)$/m.exec(content)
  if (rssMatch === null || threadsMatch === null) return null
  return {
    rssBytes: Number.parseInt(rssMatch[1]!, 10) * 1024,
    threads: Number.parseInt(threadsMatch[1]!, 10),
  }
}

export function parseProcStat(content: string): ProcStatSample | null {
  const open = content.indexOf("(")
  const close = content.lastIndexOf(")")
  if (open < 1 || close <= open) return null
  const pid = Number.parseInt(content.slice(0, open).trim(), 10)
  const comm = content.slice(open + 1, close)
  const fields = content
    .slice(close + 1)
    .trim()
    .split(/\s+/)
  if (fields.length < 2) return null
  const ppid = Number.parseInt(fields[1]!, 10)
  if (!Number.isSafeInteger(pid) || !Number.isSafeInteger(ppid)) return null
  return { pid, ppid, comm }
}

export function descendantPids(
  rootPid: number,
  processes: readonly ProcStatSample[],
): number[] {
  const byParent = new Map<number, number[]>()
  for (const entry of processes) {
    const existing = byParent.get(entry.ppid)
    if (existing === undefined) byParent.set(entry.ppid, [entry.pid])
    else existing.push(entry.pid)
  }
  const result: number[] = []
  const queue = [...(byParent.get(rootPid) ?? [])]
  const seen = new Set<number>([rootPid])
  while (queue.length > 0) {
    const current = queue.shift()!
    if (seen.has(current)) continue
    seen.add(current)
    result.push(current)
    const children = byParent.get(current)
    if (children !== undefined) {
      for (const child of children) queue.push(child)
    }
  }
  return result
}

export function resolveBinaryPath(
  explicit: string | undefined,
  candidates: readonly string[],
  exists: (path: string) => boolean,
  hint: string,
): string {
  if (explicit !== undefined) {
    const absolute = resolve(explicit)
    if (!exists(absolute)) {
      throw new Error(`binary not found at ${absolute} (${hint})`)
    }
    return absolute
  }
  for (const candidate of candidates) {
    const absolute = resolve(candidate)
    if (exists(absolute)) return absolute
  }
  throw new Error(`binary not found in ${candidates.join(", ")} (${hint})`)
}

export function summarizeResources(
  snapshots: readonly ResourceSnapshot[],
): ResourceSummary {
  if (snapshots.length === 0) {
    return {
      sampleCount: 0,
      gatewayPeakRssBytes: null,
      gatewayPeakThreads: null,
      gatewayPeakFds: null,
      peakAgentProcesses: null,
      minAgentProcesses: null,
      peakAgentsRssBytes: null,
    }
  }
  let gatewayPeakRssBytes: number | null = null
  let gatewayPeakThreads: number | null = null
  let gatewayPeakFds: number | null = null
  let peakAgentProcesses: number | null = null
  let minAgentProcesses: number | null = null
  let peakAgentsRssBytes: number | null = null

  for (const snap of snapshots) {
    if (
      snap.gatewayRssBytes !== null &&
      (gatewayPeakRssBytes === null || snap.gatewayRssBytes > gatewayPeakRssBytes)
    ) {
      gatewayPeakRssBytes = snap.gatewayRssBytes
    }
    if (
      snap.gatewayThreads !== null &&
      (gatewayPeakThreads === null || snap.gatewayThreads > gatewayPeakThreads)
    ) {
      gatewayPeakThreads = snap.gatewayThreads
    }
    if (
      snap.gatewayFds !== null &&
      (gatewayPeakFds === null || snap.gatewayFds > gatewayPeakFds)
    ) {
      gatewayPeakFds = snap.gatewayFds
    }
    if (
      snap.agentProcesses !== null &&
      (peakAgentProcesses === null || snap.agentProcesses > peakAgentProcesses)
    ) {
      peakAgentProcesses = snap.agentProcesses
    }
    if (
      snap.agentProcesses !== null &&
      (minAgentProcesses === null || snap.agentProcesses < minAgentProcesses)
    ) {
      minAgentProcesses = snap.agentProcesses
    }
    if (
      snap.agentsRssBytes !== null &&
      (peakAgentsRssBytes === null || snap.agentsRssBytes > peakAgentsRssBytes)
    ) {
      peakAgentsRssBytes = snap.agentsRssBytes
    }
  }

  return {
    sampleCount: snapshots.length,
    gatewayPeakRssBytes,
    gatewayPeakThreads,
    gatewayPeakFds,
    peakAgentProcesses,
    minAgentProcesses,
    peakAgentsRssBytes,
  }
}

export async function runBounded<T, R>(
  items: readonly T[],
  concurrency: number,
  worker: (item: T, index: number) => Promise<R>,
): Promise<R[]> {
  if (concurrency < 1) {
    throw new Error(`concurrency must be >= 1, got ${concurrency}`)
  }
  const results = new Array<R>(items.length)
  let cursor = 0
  let failed = false
  let firstError: unknown
  const laneCount = Math.min(concurrency, items.length)
  const lanes = Array.from({ length: laneCount }, async () => {
    for (;;) {
      if (failed) return
      const index = cursor
      cursor += 1
      if (index >= items.length) return
      try {
        results[index] = await worker(items[index]!, index)
      } catch (error) {
        if (!failed) {
          failed = true
          firstError = error
        }
        return
      }
    }
  })
  await Promise.allSettled(lanes)
  if (failed) throw firstError
  return results
}

export function evaluateScaleVerdict(input: {
  readonly config: Pick<ScaleConfig, "conversations" | "sockets" | "rounds" | "p99Ms">
  readonly achieved: AchievedCounts
  readonly turnLatencyMs: LatencySummary
  readonly parkResume: ParkResumeResult
  readonly holdGatewayAlive: boolean
  readonly failures: readonly string[]
}): ScaleVerdict {
  const reasons: string[] = []
  const expectedTurns = input.config.conversations * input.config.rounds

  if (input.achieved.sockets !== input.config.sockets) {
    reasons.push(
      `socket count mismatch: requested ${input.config.sockets}, achieved ${input.achieved.sockets}`,
    )
  }
  if (input.achieved.conversations !== input.config.conversations) {
    reasons.push(
      `conversation count mismatch: requested ${input.config.conversations}, achieved ${input.achieved.conversations}`,
    )
  }
  if (input.achieved.rounds !== input.config.rounds) {
    reasons.push(
      `round count mismatch: requested ${input.config.rounds}, achieved ${input.achieved.rounds}`,
    )
  }
  if (input.achieved.turns !== expectedTurns) {
    reasons.push(
      `turn count mismatch: requested ${expectedTurns}, achieved ${input.achieved.turns}`,
    )
  }
  if (input.achieved.minListedConversations < input.config.conversations) {
    reasons.push(
      `listed conversation count mismatch: requested at least ${input.config.conversations}, saw ${input.achieved.minListedConversations}`,
    )
  }
  if (!input.holdGatewayAlive) {
    reasons.push("gateway did not remain healthy during hold period")
  }
  if (input.config.p99Ms > 0) {
    if (input.turnLatencyMs.count === 0) {
      reasons.push(
        `turn p99 threshold ${input.config.p99Ms} ms could not be verified: no turn samples recorded`,
      )
    } else if (input.turnLatencyMs.p99 > input.config.p99Ms) {
      reasons.push(
        `turn p99 latency ${input.turnLatencyMs.p99} ms exceeded threshold ${input.config.p99Ms} ms`,
      )
    }
  }
  if (input.parkResume.enabled) {
    if (
      !input.parkResume.measurementAvailable ||
      input.parkResume.remainingAgents === null
    ) {
      reasons.push(
        "agent parking could not be verified: process measurements are unavailable",
      )
    } else if (!input.parkResume.parkedAll || input.parkResume.remainingAgents > 0) {
      reasons.push(
        `agents failed to park: ${input.parkResume.remainingAgents} still running`,
      )
    }
    if (input.parkResume.resumedTurns !== input.config.conversations) {
      reasons.push(
        `resume turn count mismatch: requested ${input.config.conversations}, achieved ${input.parkResume.resumedTurns}`,
      )
    }
    if (
      input.config.p99Ms > 0 &&
      input.parkResume.resumeLatencyMs.count > 0 &&
      input.parkResume.resumeLatencyMs.p99 > input.config.p99Ms
    ) {
      reasons.push(
        `resume turn p99 latency ${input.parkResume.resumeLatencyMs.p99} ms exceeded threshold ${input.config.p99Ms} ms`,
      )
    }
  }
  for (const failure of input.failures) {
    reasons.push(failure)
  }

  return { ok: reasons.length === 0, reasons }
}
