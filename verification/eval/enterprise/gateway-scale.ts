import { randomUUID } from "node:crypto"
import {
  chmodSync,
  existsSync,
  mkdirSync,
  mkdtempSync,
  readdirSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from "node:fs"
import { tmpdir } from "node:os"
import { dirname, join } from "node:path"
import { pathToFileURL } from "node:url"
import type { SessionObserveCursor } from "@nessa/client/internal"
import type { GatewayEndpoint, PersonClient } from "../src/api.ts"
import { AGENT_MODELS } from "../src/agents.ts"
import { repoRoot } from "../src/capabilities.ts"
import { newChat } from "../src/client-steps.ts"
import {
  appTokenOf,
  freePort,
  gatewayEnvironment,
  provisionOwner,
  STOP_GRACE_MS,
} from "../src/gateway-env.ts"
import { waitHealthy } from "../src/gateway-health.ts"
import { connectPerson } from "../src/person.ts"
import { systemProcesses } from "../src/process.ts"
import { realTimer, type Timer } from "../src/time.ts"
import {
  descendantPids,
  evaluateScaleVerdict,
  parseProcStat,
  parseProcStatus,
  parseScaleConfig,
  resolveBinaryPath,
  runBounded,
  summarizeLatencies,
  summarizeResources,
  type LatencySummary,
  type ParkResumeResult,
  type ProcStatSample,
  type ResourceSnapshot,
  type ScaleConfig,
} from "./gateway-scale-model.ts"

const EXECUTABLE_SUFFIX = process.platform === "win32" ? ".exe" : ""

type RoundSummary = {
  readonly round: number
  readonly durationMs: number
  readonly requested: number
  readonly achieved: number
  readonly latencyMs: LatencySummary
}

type SocketListMeasurement = {
  readonly firstPageMs: number
  readonly completeListMs: number
  readonly pages: number
  readonly seenCount: number
  readonly missingIds: readonly string[]
}

function usageText(): string {
  return [
    "Usage: pnpm test:scale [-- [options]]",
    "",
    "Options (each also reads NESSA_SCALE_<NAME>):",
    "  --conversations <n>    Conversations to create (NESSA_SCALE_CONVERSATIONS)",
    "  --sockets <n>          Client sockets to open (NESSA_SCALE_SOCKETS)",
    "  --rounds <n>           Turn rounds across all conversations (NESSA_SCALE_ROUNDS)",
    "  --hold-seconds <n>     Idle hold duration in seconds (NESSA_SCALE_HOLD_SECONDS)",
    "  --p99-ms <n>           Fail if turn p99 exceeds ms, 0 disables (NESSA_SCALE_P99_MS)",
    "  --idle-seconds <n>     Enable agent parking + resume test (NESSA_SCALE_IDLE_SECONDS)",
    "  --concurrency <n>      Max concurrent operations (NESSA_SCALE_CONCURRENCY)",
    "  --turn-timeout-ms <n>  Per-turn timeout in ms (NESSA_SCALE_TURN_TIMEOUT_MS)",
    "  --out <dir>            Write verdict.json to directory (NESSA_SCALE_OUT / SCALE_EVIDENCE)",
    "  --gateway <path>       Gateway binary path (NESSA_SCALE_GATEWAY)",
    "  --agent <path>         scale_agent binary path (NESSA_SCALE_AGENT)",
    "  --help                 Show this help",
  ].join("\n")
}

function readClaudeHarnessSpec(): { readonly name: string; readonly version: string } {
  const pkgPath = join(repoRoot, "crates/nessa-sdk/harnesses/claude-acp/package.json")
  const parsed = JSON.parse(readFileSync(pkgPath, "utf8")) as {
    readonly dependencies?: Readonly<Record<string, string>>
  }
  const deps = parsed.dependencies ?? {}
  const entries = Object.entries(deps)
  if (entries.length === 0) {
    throw new Error(`no adapter dependency declared in ${pkgPath}`)
  }
  const [name, version] = entries[0]!
  return { name, version }
}

function writeScaleConfig(
  configPath: string,
  workspace: string,
  agentBinary: string,
  harness: { readonly name: string; readonly version: string },
  idleSeconds: number,
): void {
  mkdirSync(dirname(configPath), { recursive: true, mode: 0o700 })
  writeFileSync(
    configPath,
    JSON.stringify({
      agents: {
        workspace,
        selected: "claude",
        mcpServers: [],
        runtimes: {
          claude: {
            command: agentBinary,
            stagedRuntime: [],
            args: [harness.name, harness.version],
            model: AGENT_MODELS.claude,
            toolsEnabled: true,
          },
        },
      },
      limits: {
        agentIdleSeconds: idleSeconds,
      },
    }),
  )
  chmodSync(configPath, 0o600)
}

function readProcSnapshot(gatewayPid: number, atMs: number): ResourceSnapshot {
  if (process.platform !== "linux") {
    return {
      atMs,
      gatewayAlive: true,
      gatewayRssBytes: null,
      gatewayThreads: null,
      gatewayFds: null,
      agentProcesses: null,
      agentsRssBytes: null,
    }
  }
  let gatewayRssBytes: number | null = null
  let gatewayThreads: number | null = null
  let gatewayFds: number | null = null
  let gatewayAlive = false
  try {
    const statusText = readFileSync(`/proc/${gatewayPid}/status`, "utf8")
    const parsed = parseProcStatus(statusText)
    if (parsed !== null) {
      gatewayRssBytes = parsed.rssBytes
      gatewayThreads = parsed.threads
      gatewayAlive = true
    }
  } catch {
    gatewayAlive = false
  }
  if (gatewayAlive) {
    try {
      gatewayFds = readdirSync(`/proc/${gatewayPid}/fd`).length
    } catch {
      gatewayFds = null
    }
  }
  const procEntries: ProcStatSample[] = []
  try {
    for (const entry of readdirSync("/proc")) {
      if (!/^\d+$/.test(entry)) continue
      try {
        const statText = readFileSync(`/proc/${entry}/stat`, "utf8")
        const parsed = parseProcStat(statText)
        if (parsed !== null) procEntries.push(parsed)
      } catch {
        continue
      }
    }
  } catch {
    return {
      atMs,
      gatewayAlive,
      gatewayRssBytes,
      gatewayThreads,
      gatewayFds,
      agentProcesses: null,
      agentsRssBytes: null,
    }
  }
  const children = descendantPids(gatewayPid, procEntries)
  let agentsRssBytes = 0
  for (const childPid of children) {
    try {
      const childStatus = parseProcStatus(
        readFileSync(`/proc/${childPid}/status`, "utf8"),
      )
      if (childStatus !== null) agentsRssBytes += childStatus.rssBytes
    } catch {
      continue
    }
  }
  return {
    atMs,
    gatewayAlive,
    gatewayRssBytes,
    gatewayThreads,
    gatewayFds,
    agentProcesses: children.length,
    agentsRssBytes,
  }
}

export type TurnClient = {
  readonly sessions: {
    follow(
      sessionId: string,
      options: {
        readonly from: "first"
        readonly kinds: readonly ["turn.ended"]
        readonly signal: AbortSignal
      },
    ): AsyncIterator<{
      readonly changes: readonly {
        readonly kind: string
        readonly turnId?: string
        readonly outcome?: string
      }[]
    }>
    send(
      params: {
        readonly sessionId: string
        readonly turnId: string
        readonly text: string
        readonly attachments: never[]
        readonly files: never[]
      },
      options: {
        readonly requestId: string
        readonly signal: AbortSignal
      },
    ): Promise<unknown>
  }
}

export async function runTurn(
  entry: { readonly id: string; readonly client: TurnClient },
  prompt: string,
  turnTimeoutMs: number,
  timer: Timer,
): Promise<number> {
  const turnId = randomUUID()
  const requestId = randomUUID()
  const controller = new AbortController()
  const timeout = AbortSignal.timeout(turnTimeoutMs)
  const signal = AbortSignal.any([controller.signal, timeout])
  const startedAt = timer.now()
  try {
    const events = entry.client.sessions.follow(entry.id, {
      from: "first",
      kinds: ["turn.ended"],
      signal,
    })
    await entry.client.sessions.send(
      {
        sessionId: entry.id,
        turnId,
        text: prompt,
        attachments: [],
        files: [],
      },
      { requestId, signal },
    )
    for (;;) {
      const step = await events.next()
      if (step.done) {
        throw new Error(`follow ended before turn ${turnId} settled on ${entry.id}`)
      }
      const matched = step.value.changes.find(
        (event) => event.kind === "turn.ended" && event.turnId === turnId,
      )
      if (matched !== undefined) {
        if (matched.outcome !== "completed") {
          throw new Error(
            `turn ${turnId} on ${entry.id} ended with outcome ${matched.outcome}`,
          )
        }
        return timer.now() - startedAt
      }
    }
  } finally {
    controller.abort()
  }
}

async function measureSocketList(
  client: PersonClient,
  expectedIds: ReadonlySet<string>,
  timer: Timer,
): Promise<SocketListMeasurement> {
  const startedAt = timer.now()
  const firstPage = await client.sessions.list({})
  const firstPageMs = timer.now() - startedAt
  const seen = new Set<string>(firstPage.items.map((item) => item.sessionId))
  let pages = 1

  if (!firstPage.complete) {
    let cursor: SessionObserveCursor | undefined
    for (;;) {
      const page = await client.sessions.listAll(
        cursor === undefined ? {} : { after: cursor },
      )
      pages += 1
      for (const item of page.items) seen.add(item.sessionId)
      if (page.complete) break
      if (page.next === undefined) {
        throw new Error("sessions.listAll returned incomplete page without cursor")
      }
      cursor = page.next
    }
  }

  const completeListMs = timer.now() - startedAt
  const missingIds: string[] = []
  for (const expectedId of expectedIds) {
    if (!seen.has(expectedId)) missingIds.push(expectedId)
  }

  return {
    firstPageMs,
    completeListMs,
    pages,
    seenCount: seen.size,
    missingIds,
  }
}

async function runScaleWorkload(config: ScaleConfig): Promise<number> {
  const timer = realTimer()
  const processes = systemProcesses()
  const runStart = timer.now()
  const tag = `gateway-scale-${randomUUID()}`

  const gatewayBinary = resolveBinaryPath(
    config.gatewayBinary,
    [
      join(repoRoot, `target/release/nessa${EXECUTABLE_SUFFIX}`),
      join(repoRoot, `target/debug/nessa${EXECUTABLE_SUFFIX}`),
    ],
    existsSync,
    "build with: cargo build --release -p nessa-server",
  )
  const agentBinary = resolveBinaryPath(
    config.agentBinary,
    [
      join(repoRoot, `target/release/examples/scale_agent${EXECUTABLE_SUFFIX}`),
      join(repoRoot, `target/debug/examples/scale_agent${EXECUTABLE_SUFFIX}`),
    ],
    existsSync,
    "build with: cargo build --release -p nessa-sdk --example scale_agent",
  )
  const harness = readClaudeHarnessSpec()

  const directory = mkdtempSync(join(tmpdir(), "nessa-scale-"))
  const clients: PersonClient[] = []
  const samples: ResourceSnapshot[] = []
  const failures: string[] = []
  const samplerAbort = new AbortController()
  let samplerTask: Promise<void> | undefined
  let gatewayChild: ReturnType<typeof processes.spawn> | undefined
  let stderrTail = ""

  let achievedSockets = 0
  let achievedConversations = 0
  let achievedRounds = 0
  let achievedTurns = 0
  let minListedConversations = 0
  let maxListedConversations = 0
  let pagesWalkedTotal = 0
  let holdGatewayAlive = true
  let holdActualSeconds = 0
  let holdStartAgents: number | null = null
  let holdEndAgents: number | null = null
  let socketDurationMs = 0
  let createDurationMs = 0
  let turnsDurationMs = 0
  let listDurationMs = 0
  let socketLatencies: number[] = []
  let createLatencies: number[] = []
  const allTurnLatencies: number[] = []
  const roundSummaries: RoundSummary[] = []
  let firstPageLatencies: number[] = []
  let completeListLatencies: number[] = []
  let parkResume: ParkResumeResult = {
    enabled: config.idleSeconds > 0,
    idleSeconds: config.idleSeconds,
    measurementAvailable: false,
    parkedAll: false,
    parkDurationMs: 0,
    remainingAgents: null,
    resumedTurns: 0,
    resumeLatencyMs: summarizeLatencies([]),
  }

  try {
    const port = await freePort()
    const env = gatewayEnvironment({ port, instance: "scale" }, directory, process.env)
    const ownerTokenFile = provisionOwner(
      gatewayBinary,
      env,
      directory,
      (command, args, procEnv) => processes.run(command, args, procEnv, tag),
    )
    const namespace = join(directory, env.NESSA_STAGE, "instances", env.NESSA_INSTANCE)
    const appTokenFile = appTokenOf(namespace)
    const credential = readFileSync(appTokenFile, "utf8").trim()
    writeScaleConfig(
      join(namespace, "config.json"),
      join(directory, "workspace"),
      agentBinary,
      harness,
      config.idleSeconds,
    )

    const url = `http://127.0.0.1:${port}`
    const endpoint: GatewayEndpoint = {
      url,
      ownerTokenFile,
      appTokenFile,
      directory,
      namespace,
    }

    gatewayChild = processes.spawn({
      command: gatewayBinary,
      args: ["server"],
      env,
      tag,
      onStderr: (chunk) => {
        stderrTail = (stderrTail + chunk.toString("utf8")).slice(-8192)
      },
    })
    await waitHealthy(url, AbortSignal.timeout(60_000))

    const gatewayPid = gatewayChild.pid
    if (gatewayPid !== undefined) {
      samples.push(readProcSnapshot(gatewayPid, Math.round(timer.now() - runStart)))
      samplerTask = (async () => {
        while (!samplerAbort.signal.aborted) {
          await timer.sleep(1000, samplerAbort.signal)
          if (samplerAbort.signal.aborted) break
          samples.push(readProcSnapshot(gatewayPid, Math.round(timer.now() - runStart)))
        }
      })()
    }

    const socketsStart = timer.now()
    const socketResults = await runBounded(
      Array.from({ length: config.sockets }, (_, index) => index),
      config.concurrency,
      async (index) => {
        const started = timer.now()
        const client = await connectPerson(endpoint, `scale-sock-${index}`, credential)
        clients.push(client)
        return { client, durationMs: timer.now() - started }
      },
    )
    socketDurationMs = timer.now() - socketsStart
    socketLatencies = socketResults.map((item) => item.durationMs)
    achievedSockets = clients.length
    if (achievedSockets !== config.sockets) {
      throw new Error(
        `socket count mismatch: requested ${config.sockets}, achieved ${achievedSockets}`,
      )
    }

    const createsStart = timer.now()
    const createResults = await runBounded(
      Array.from({ length: config.conversations }, (_, index) => index),
      config.concurrency,
      async (index) => {
        const socketIndex = index % clients.length
        const client = clients[socketIndex]!
        const started = timer.now()
        const made = await newChat(client, { agent: "claude" })
        return {
          entry: { id: made.sessionId, socketIndex, client },
          durationMs: timer.now() - started,
        }
      },
    )
    createDurationMs = timer.now() - createsStart
    const conversations = createResults.map((item) => item.entry)
    createLatencies = createResults.map((item) => item.durationMs)
    achievedConversations = conversations.length
    if (achievedConversations !== config.conversations) {
      throw new Error(
        `conversation count mismatch: requested ${config.conversations}, achieved ${achievedConversations}`,
      )
    }

    const turnsStart = timer.now()
    for (let round = 0; round < config.rounds; round += 1) {
      const roundStart = timer.now()
      const latencies = await runBounded(
        conversations,
        config.concurrency,
        (entry, index) =>
          runTurn(
            entry,
            `scale-round-${round}-conv-${index}`,
            config.turnTimeoutMs,
            timer,
          ),
      )
      const roundDurationMs = timer.now() - roundStart
      for (const latency of latencies) allTurnLatencies.push(latency)
      achievedTurns += latencies.length
      achievedRounds += 1
      roundSummaries.push({
        round,
        durationMs: Math.round(roundDurationMs * 100) / 100,
        requested: config.conversations,
        achieved: latencies.length,
        latencyMs: summarizeLatencies(latencies),
      })
      if (latencies.length !== config.conversations) {
        throw new Error(
          `round ${round} turn count mismatch: requested ${config.conversations}, achieved ${latencies.length}`,
        )
      }
    }
    turnsDurationMs = timer.now() - turnsStart

    if (config.holdSeconds > 0) {
      const holdStart = timer.now()
      const startSnap =
        gatewayPid !== undefined
          ? readProcSnapshot(gatewayPid, Math.round(holdStart - runStart))
          : null
      holdStartAgents = startSnap?.agentProcesses ?? null
      await timer.sleep(Math.round(config.holdSeconds * 1000))
      try {
        await waitHealthy(url, AbortSignal.timeout(10_000))
        holdGatewayAlive = true
      } catch {
        holdGatewayAlive = false
      }
      const holdEnd = timer.now()
      holdActualSeconds = Math.round(((holdEnd - holdStart) / 1000) * 100) / 100
      const endSnap =
        gatewayPid !== undefined
          ? readProcSnapshot(gatewayPid, Math.round(holdEnd - runStart))
          : null
      holdEndAgents = endSnap?.agentProcesses ?? null
    }

    if (config.idleSeconds > 0 && gatewayPid !== undefined) {
      const parkStart = timer.now()
      const parkDeadlineMs = Math.max(30, config.idleSeconds * 3) * 1000
      let remaining = readProcSnapshot(
        gatewayPid,
        Math.round(parkStart - runStart),
      ).agentProcesses
      while (
        remaining !== null &&
        remaining > 0 &&
        timer.now() - parkStart < parkDeadlineMs
      ) {
        await timer.sleep(1000)
        remaining = readProcSnapshot(
          gatewayPid,
          Math.round(timer.now() - runStart),
        ).agentProcesses
      }
      const parkDurationMs = Math.round((timer.now() - parkStart) * 100) / 100
      const measurementAvailable = remaining !== null
      const parkedAll = measurementAvailable && remaining === 0
      let resumeLatencies: number[] = []
      if (parkedAll) {
        resumeLatencies = await runBounded(
          conversations,
          config.concurrency,
          (entry, index) =>
            runTurn(entry, `scale-resume-conv-${index}`, config.turnTimeoutMs, timer),
        )
      }
      parkResume = {
        enabled: true,
        idleSeconds: config.idleSeconds,
        measurementAvailable,
        parkedAll,
        parkDurationMs,
        remainingAgents: remaining,
        resumedTurns: resumeLatencies.length,
        resumeLatencyMs: summarizeLatencies(resumeLatencies),
      }
    }

    const expectedIds = new Set(conversations.map((entry) => entry.id))
    const listStart = timer.now()
    const listResults = await runBounded(clients, config.concurrency, (client) =>
      measureSocketList(client, expectedIds, timer),
    )
    listDurationMs = timer.now() - listStart
    firstPageLatencies = listResults.map((item) => item.firstPageMs)
    completeListLatencies = listResults.map((item) => item.completeListMs)
    pagesWalkedTotal = listResults.reduce((sum, item) => sum + item.pages, 0)
    minListedConversations =
      listResults.length === 0
        ? 0
        : Math.min(...listResults.map((item) => item.seenCount))
    maxListedConversations =
      listResults.length === 0
        ? 0
        : Math.max(...listResults.map((item) => item.seenCount))
    for (const [socketIndex, result] of listResults.entries()) {
      if (result.missingIds.length > 0) {
        failures.push(
          `socket ${socketIndex} missed ${result.missingIds.length} conversations`,
        )
      }
    }
  } catch (error) {
    const message = error instanceof Error ? error.message : String(error)
    failures.push(
      stderrTail.trim() === ""
        ? message
        : `${message} (gateway stderr tail: ${stderrTail.trim().slice(-500)})`,
    )
  } finally {
    samplerAbort.abort()
    if (samplerTask !== undefined) await samplerTask.catch(() => undefined)
    for (const client of clients) {
      try {
        client.close()
      } catch {
        continue
      }
    }
    if (gatewayChild !== undefined && gatewayChild.pid !== undefined) {
      processes.signalGroup(gatewayChild.pid, "SIGINT")
      const exited = await Promise.race([
        gatewayChild.exited.then(() => true),
        timer.sleep(STOP_GRACE_MS).then(() => false),
      ])
      if (!exited) {
        processes.signalGroup(gatewayChild.pid, "SIGKILL")
        await gatewayChild.exited.catch(() => undefined)
      }
    }
    rmSync(directory, { recursive: true, force: true })
  }

  const turnLatencyMs = summarizeLatencies(allTurnLatencies)
  const resources = summarizeResources(samples)
  const verdict = evaluateScaleVerdict({
    config,
    achieved: {
      sockets: achievedSockets,
      conversations: achievedConversations,
      rounds: achievedRounds,
      turns: achievedTurns,
      minListedConversations,
    },
    turnLatencyMs,
    parkResume,
    holdGatewayAlive,
    failures,
  })

  const report = {
    config: {
      conversations: config.conversations,
      sockets: config.sockets,
      rounds: config.rounds,
      holdSeconds: config.holdSeconds,
      p99Ms: config.p99Ms,
      idleSeconds: config.idleSeconds,
      concurrency: config.concurrency,
      turnTimeoutMs: config.turnTimeoutMs,
    },
    requested: {
      sockets: config.sockets,
      conversations: config.conversations,
      rounds: config.rounds,
      turns: config.conversations * config.rounds,
    },
    achieved: {
      sockets: achievedSockets,
      conversations: achievedConversations,
      rounds: achievedRounds,
      turns: achievedTurns,
      minListedConversations,
      maxListedConversations,
    },
    phases: {
      sockets: {
        durationMs: Math.round(socketDurationMs * 100) / 100,
        latencyMs: summarizeLatencies(socketLatencies),
      },
      creates: {
        durationMs: Math.round(createDurationMs * 100) / 100,
        latencyMs: summarizeLatencies(createLatencies),
      },
      turns: {
        durationMs: Math.round(turnsDurationMs * 100) / 100,
        latencyMs: turnLatencyMs,
        rounds: roundSummaries,
      },
      hold: {
        requestedSeconds: config.holdSeconds,
        actualSeconds: holdActualSeconds,
        gatewayAlive: holdGatewayAlive,
        agentProcessesStart: holdStartAgents,
        agentProcessesEnd: holdEndAgents,
      },
      parkResume,
      list: {
        durationMs: Math.round(listDurationMs * 100) / 100,
        socketsChecked: firstPageLatencies.length,
        pagesWalked: pagesWalkedTotal,
        firstPageLatencyMs: summarizeLatencies(firstPageLatencies),
        completeListLatencyMs: summarizeLatencies(completeListLatencies),
        minConversationsSeen: minListedConversations,
        maxConversationsSeen: maxListedConversations,
      },
    },
    resources,
    totalDurationMs: Math.round((timer.now() - runStart) * 100) / 100,
    verdict,
  }

  const formatted = `${JSON.stringify(report, null, 2)}\n`
  process.stdout.write(formatted)
  if (config.outDir !== undefined) {
    mkdirSync(config.outDir, { recursive: true })
    writeFileSync(join(config.outDir, "verdict.json"), formatted, "utf8")
  }

  return verdict.ok ? 0 : 1
}

async function main(): Promise<void> {
  const config = parseScaleConfig(process.argv.slice(2), process.env)
  if (config.help) {
    process.stdout.write(`${usageText()}\n`)
    return
  }
  const code = await runScaleWorkload(config)
  process.exitCode = code
}

const isEntry =
  process.argv[1] !== undefined && import.meta.url === pathToFileURL(process.argv[1]).href

if (isEntry) {
  main().catch((error: unknown) => {
    const message = error instanceof Error ? error.message : String(error)
    process.stderr.write(`gateway-scale failed: ${message}\n`)
    process.exitCode = 1
  })
}
