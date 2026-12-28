import assert from "node:assert/strict"
import { isAbsolute, resolve } from "node:path"
import test from "node:test"
import { realTimer } from "../src/time.ts"
import { runTurn, type TurnClient } from "./gateway-scale.ts"
import {
  DEFAULT_SCALE_CONFIG,
  descendantPids,
  evaluateScaleVerdict,
  parseProcStat,
  parseProcStatus,
  parseScaleConfig,
  percentile,
  resolveBinaryPath,
  runBounded,
  summarizeLatencies,
  summarizeResources,
} from "./gateway-scale-model.ts"

test("parseScaleConfig reads defaults and all five NESSA_SCALE_* env vars", () => {
  const defaults = parseScaleConfig([], {})
  assert.equal(defaults.conversations, DEFAULT_SCALE_CONFIG.conversations)
  assert.equal(defaults.sockets, DEFAULT_SCALE_CONFIG.sockets)
  assert.equal(defaults.rounds, DEFAULT_SCALE_CONFIG.rounds)
  assert.equal(defaults.holdSeconds, DEFAULT_SCALE_CONFIG.holdSeconds)
  assert.equal(defaults.p99Ms, DEFAULT_SCALE_CONFIG.p99Ms)
  assert.equal(defaults.help, false)

  const fromEnv = parseScaleConfig([], {
    NESSA_SCALE_CONVERSATIONS: "2000",
    NESSA_SCALE_SOCKETS: "500",
    NESSA_SCALE_ROUNDS: "3",
    NESSA_SCALE_HOLD_SECONDS: "15",
    NESSA_SCALE_P99_MS: "250.5",
    NESSA_SCALE_IDLE_SECONDS: "20",
    NESSA_SCALE_CONCURRENCY: "32",
    SCALE_EVIDENCE: "/tmp/scale-out",
  })
  assert.equal(fromEnv.conversations, 2000)
  assert.equal(fromEnv.sockets, 500)
  assert.equal(fromEnv.rounds, 3)
  assert.equal(fromEnv.holdSeconds, 15)
  assert.equal(fromEnv.p99Ms, 250.5)
  assert.equal(fromEnv.idleSeconds, 20)
  assert.equal(fromEnv.concurrency, 32)
  assert.equal(fromEnv.outDir, "/tmp/scale-out")
})

test("parseScaleConfig lets CLI flags override env vars and rejects bad values", () => {
  const overridden = parseScaleConfig(
    [
      "--",
      "--conversations",
      "12",
      "--sockets",
      "4",
      "--rounds",
      "1",
      "--hold-seconds",
      "2",
      "--p99-ms",
      "500",
      "--out",
      "/tmp/custom",
    ],
    {
      NESSA_SCALE_CONVERSATIONS: "2000",
      NESSA_SCALE_SOCKETS: "500",
    },
  )
  assert.equal(overridden.conversations, 12)
  assert.equal(overridden.sockets, 4)
  assert.equal(overridden.rounds, 1)
  assert.equal(overridden.holdSeconds, 2)
  assert.equal(overridden.p99Ms, 500)
  assert.equal(overridden.outDir, "/tmp/custom")

  assert.throws(
    () => parseScaleConfig([], { NESSA_SCALE_CONVERSATIONS: "0" }),
    /NESSA_SCALE_CONVERSATIONS/,
  )
  assert.throws(
    () => parseScaleConfig([], { NESSA_SCALE_SOCKETS: "-2" }),
    /NESSA_SCALE_SOCKETS/,
  )
  assert.throws(
    () => parseScaleConfig([], { NESSA_SCALE_P99_MS: "abc" }),
    /NESSA_SCALE_P99_MS/,
  )
  assert.throws(() => parseScaleConfig(["--unknown"], {}), /unknown flag/)
  assert.throws(() => parseScaleConfig(["--conversations"], {}), /requires a value/)
})

test("resolveBinaryPath resolves relative explicit and candidate binary paths to absolute paths", () => {
  const expectedAgent = resolve("target/release/examples/scale_agent")
  const seenPaths: string[] = []
  const resolvedExplicit = resolveBinaryPath(
    "target/release/examples/scale_agent",
    [],
    (candidate) => {
      seenPaths.push(candidate)
      return candidate === expectedAgent
    },
    "build scale_agent",
  )
  assert.equal(isAbsolute(resolvedExplicit), true)
  assert.equal(resolvedExplicit, expectedAgent)
  assert.deepEqual(seenPaths, [expectedAgent])

  const expectedCandidate = resolve("target/debug/nessa")
  const resolvedCandidate = resolveBinaryPath(
    undefined,
    ["target/release/nessa", "target/debug/nessa"],
    (candidate) => candidate === expectedCandidate,
    "build nessa",
  )
  assert.equal(isAbsolute(resolvedCandidate), true)
  assert.equal(resolvedCandidate, expectedCandidate)

  assert.throws(
    () => resolveBinaryPath("missing/bin", [], () => false, "hint"),
    new RegExp(resolve("missing/bin").replace(/[.*+?^${}()|[\]\\]/g, "\\$&")),
  )
})

test("summarizeLatencies computes exact nearest-rank percentiles and mean", () => {
  assert.deepEqual(summarizeLatencies([]), {
    count: 0,
    min: 0,
    p50: 0,
    p95: 0,
    p99: 0,
    max: 0,
    mean: 0,
  })
  assert.equal(percentile([], 99), 0)

  const samples = Array.from({ length: 100 }, (_, index) => 100 - index)
  const summary = summarizeLatencies(samples)
  assert.equal(summary.count, 100)
  assert.equal(summary.min, 1)
  assert.equal(summary.p50, 50)
  assert.equal(summary.p95, 95)
  assert.equal(summary.p99, 99)
  assert.equal(summary.max, 100)
  assert.equal(summary.mean, 50.5)
})

test("parseProcStatus, parseProcStat, descendantPids, and summarizeResources parse Linux proc data", () => {
  const status = parseProcStatus(
    "Name:\tnessa\nVmSize:\t512000 kB\nVmRSS:\t20480 kB\nThreads:\t14\n",
  )
  assert.deepEqual(status, { rssBytes: 20480 * 1024, threads: 14 })
  assert.equal(parseProcStatus("Name:\tnessa\n"), null)

  const stat = parseProcStat("42 (scale (agent) 1) S 10 42 42 0 -1 4194304")
  assert.deepEqual(stat, { pid: 42, ppid: 10, comm: "scale (agent) 1" })
  assert.equal(parseProcStat("invalid"), null)

  const tree = descendantPids(100, [
    { pid: 100, ppid: 1, comm: "nessa" },
    { pid: 101, ppid: 100, comm: "scale_agent" },
    { pid: 102, ppid: 100, comm: "scale_agent" },
    { pid: 103, ppid: 101, comm: "child" },
    { pid: 200, ppid: 1, comm: "other" },
  ])
  assert.deepEqual(
    tree.sort((a, b) => a - b),
    [101, 102, 103],
  )

  const resources = summarizeResources([
    {
      atMs: 0,
      gatewayAlive: true,
      gatewayRssBytes: 1000,
      gatewayThreads: 8,
      gatewayFds: 20,
      agentProcesses: 4,
      agentsRssBytes: 400,
    },
    {
      atMs: 1000,
      gatewayAlive: true,
      gatewayRssBytes: 2500,
      gatewayThreads: 12,
      gatewayFds: 35,
      agentProcesses: 0,
      agentsRssBytes: 0,
    },
  ])
  assert.deepEqual(resources, {
    sampleCount: 2,
    gatewayPeakRssBytes: 2500,
    gatewayPeakThreads: 12,
    gatewayPeakFds: 35,
    peakAgentProcesses: 4,
    minAgentProcesses: 0,
    peakAgentsRssBytes: 400,
  })

  const unavailable = summarizeResources([
    {
      atMs: 0,
      gatewayAlive: true,
      gatewayRssBytes: null,
      gatewayThreads: null,
      gatewayFds: null,
      agentProcesses: null,
      agentsRssBytes: null,
    },
  ])
  assert.deepEqual(unavailable, {
    sampleCount: 1,
    gatewayPeakRssBytes: null,
    gatewayPeakThreads: null,
    gatewayPeakFds: null,
    peakAgentProcesses: null,
    minAgentProcesses: null,
    peakAgentsRssBytes: null,
  })
})

test("runBounded enforces concurrency ceiling and preserves item order", async () => {
  let inFlight = 0
  let peak = 0
  const items = Array.from({ length: 15 }, (_, index) => index)
  const output = await runBounded(items, 4, async (item) => {
    inFlight += 1
    if (inFlight > peak) peak = inFlight
    await new Promise((resolvePromise) => setTimeout(resolvePromise, 5))
    inFlight -= 1
    return item * 2
  })
  assert.ok(peak <= 4, `peak concurrency ${peak} <= 4`)
  assert.ok(peak >= 2, `peak concurrency ${peak} >= 2`)
  assert.deepEqual(
    output,
    items.map((item) => item * 2),
  )
  assert.deepEqual(await runBounded([], 4, async () => 1), [])
  await assert.rejects(
    () => runBounded([1], 0, async () => 1),
    /concurrency must be >= 1/,
  )
})

test("runBounded stops scheduling on failure, drains in-flight work, and preserves registered items", async () => {
  const started: number[] = []
  const opened: number[] = []
  let slowFinished = false
  let releaseSlow: (() => void) | undefined
  const slowGate = new Promise<void>((resolvePromise) => {
    releaseSlow = resolvePromise
  })

  const run = runBounded([0, 1, 2, 3, 4], 2, async (item) => {
    started.push(item)
    if (item === 0) {
      await slowGate
      opened.push(item)
      slowFinished = true
      return item
    }
    if (item === 1) {
      setTimeout(() => releaseSlow?.(), 15)
      throw new Error("socket-1 failed")
    }
    opened.push(item)
    return item
  })

  await assert.rejects(run, /socket-1 failed/)
  assert.equal(slowFinished, true)
  assert.deepEqual(started, [0, 1])
  assert.deepEqual(opened, [0])
})

test("evaluateScaleVerdict enforces requested vs achieved counts, p99 threshold, and park/resume", () => {
  const baseInput = {
    config: { conversations: 10, sockets: 4, rounds: 2, p99Ms: 100 },
    achieved: {
      sockets: 4,
      conversations: 10,
      rounds: 2,
      turns: 20,
      minListedConversations: 10,
    },
    turnLatencyMs: summarizeLatencies([10, 20, 30, 80]),
    parkResume: {
      enabled: false,
      idleSeconds: 0,
      measurementAvailable: false,
      parkedAll: false,
      parkDurationMs: 0,
      remainingAgents: null,
      resumedTurns: 0,
      resumeLatencyMs: summarizeLatencies([]),
    },
    holdGatewayAlive: true,
    failures: [],
  }

  assert.deepEqual(evaluateScaleVerdict(baseInput), { ok: true, reasons: [] })

  const countMismatch = evaluateScaleVerdict({
    ...baseInput,
    achieved: {
      sockets: 3,
      conversations: 8,
      rounds: 1,
      turns: 8,
      minListedConversations: 7,
    },
  })
  assert.equal(countMismatch.ok, false)
  assert.ok(
    countMismatch.reasons.some((reason) => reason.includes("socket count mismatch")),
  )
  assert.ok(
    countMismatch.reasons.some((reason) =>
      reason.includes("conversation count mismatch"),
    ),
  )
  assert.ok(
    countMismatch.reasons.some((reason) => reason.includes("round count mismatch")),
  )
  assert.ok(
    countMismatch.reasons.some((reason) => reason.includes("turn count mismatch")),
  )
  assert.ok(
    countMismatch.reasons.some((reason) =>
      reason.includes("listed conversation count mismatch"),
    ),
  )

  const p99Breach = evaluateScaleVerdict({
    ...baseInput,
    turnLatencyMs: summarizeLatencies([10, 20, 150]),
  })
  assert.equal(p99Breach.ok, false)
  assert.ok(
    p99Breach.reasons.some((reason) => reason.includes("exceeded threshold 100 ms")),
  )

  const p99Disabled = evaluateScaleVerdict({
    ...baseInput,
    config: { ...baseInput.config, p99Ms: 0 },
    turnLatencyMs: summarizeLatencies([10, 20, 5000]),
  })
  assert.equal(p99Disabled.ok, true)

  const parkFailed = evaluateScaleVerdict({
    ...baseInput,
    parkResume: {
      enabled: true,
      idleSeconds: 10,
      measurementAvailable: true,
      parkedAll: false,
      parkDurationMs: 30_000,
      remainingAgents: 2,
      resumedTurns: 0,
      resumeLatencyMs: summarizeLatencies([]),
    },
  })
  assert.equal(parkFailed.ok, false)
  assert.ok(parkFailed.reasons.some((reason) => reason.includes("agents failed to park")))
  assert.ok(
    parkFailed.reasons.some((reason) => reason.includes("resume turn count mismatch")),
  )

  const parkUnavailable = evaluateScaleVerdict({
    ...baseInput,
    parkResume: {
      enabled: true,
      idleSeconds: 10,
      measurementAvailable: false,
      parkedAll: false,
      parkDurationMs: 0,
      remainingAgents: null,
      resumedTurns: 0,
      resumeLatencyMs: summarizeLatencies([]),
    },
  })
  assert.equal(parkUnavailable.ok, false)
  assert.ok(
    parkUnavailable.reasons.some((reason) =>
      reason.includes("process measurements are unavailable"),
    ),
  )
})

test("runTurn propagates the turn timeout abort signal into sessions.send", async () => {
  let followSignal: AbortSignal | undefined
  let sendSignal: AbortSignal | undefined

  const stalledClient: TurnClient = {
    sessions: {
      follow(_sessionId, options) {
        followSignal = options.signal
        return {
          next: () => new Promise(() => undefined),
        }
      },
      send(_params, options) {
        sendSignal = options.signal
        return new Promise((_resolve, reject) => {
          const keepAlive = setTimeout(() => undefined, 10_000)
          options.signal.addEventListener(
            "abort",
            () => {
              clearTimeout(keepAlive)
              reject(options.signal.reason ?? new Error("aborted"))
            },
            { once: true },
          )
        })
      },
    },
  }

  const startedAt = performance.now()
  await assert.rejects(
    () => runTurn({ id: "session-1", client: stalledClient }, "ping", 40, realTimer()),
    (error: unknown) => error instanceof Error && error.name === "TimeoutError",
  )
  const elapsedMs = performance.now() - startedAt
  assert.ok(elapsedMs < 2000, `stalled send aborted promptly (${elapsedMs} ms)`)
  assert.ok(sendSignal !== undefined && sendSignal === followSignal)
  assert.equal(sendSignal.aborted, true)
})
