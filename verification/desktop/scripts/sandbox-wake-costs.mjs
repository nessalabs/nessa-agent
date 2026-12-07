#!/usr/bin/env node
import { execFileSync } from "node:child_process"
import { randomUUID } from "node:crypto"
import {
  cpSync,
  existsSync,
  mkdirSync,
  mkdtempSync,
  readdirSync,
  rmSync,
  statSync,
  writeFileSync,
} from "node:fs"
import { tmpdir } from "node:os"
import { dirname, join, relative } from "node:path"
import { setTimeout as sleep } from "node:timers/promises"
import { parseArgs } from "node:util"
import {
  STRESS,
  stressScenario,
} from "../../../scripts/mcp-test-server/scenarios/stress.mjs"
import { startLocalGateway } from "../../../scripts/mcp-test-server/local-gateway.mjs"
import { connectClient } from "./lib/gateway-stack.mjs"
import { viewUntil } from "./lib/replica-pair.mjs"
import { cost, poissonTrace, quantile, replayAll } from "./lib/sandbox-cost-model.mjs"
import {
  SANDBOX_AGENT,
  alive,
  recordedRunners,
  runnerWrapper,
  sandboxMeasures,
} from "./lib/sandbox-gateway.mjs"
import { freePort, repoRoot } from "./lib/server.mjs"

const { values } = parseArgs({
  options: {
    wakes: { type: "string", default: "20" },
    sizes: { type: "string", default: "10,500" },
    source: { type: "string", default: join(repoRoot, "node_modules/.pnpm") },
    seed: { type: "string", default: "1" },
    out: { type: "string" },
    "cost-only": { type: "boolean", default: false },
    help: { type: "boolean", short: "h", default: false },
  },
})

if (values.help) {
  console.error(
    "node verification/desktop/scripts/sandbox-wake-costs.mjs [--wakes 20] [--sizes 10,500 (MB)] [--source <folder to fill workspaces from>] [--seed 1] [--cost-only] [--out file]",
  )
  process.exit(0)
}

const log = (...parts) => console.error("[sandbox-wake-costs]", ...parts)
const INSTANCE = "sandbox-wake-costs"
const IDLE_MS = 1_500

/** Prices read on 2026-12-06; the page docs/design/logical-gateway/sandbox-costs.md names each source. */
const PRICES = {
  "fly shared-cpu-1x 2 GB": {
    awakePerSecond: 12.7 / (30 * 86_400),
    asleepDiskGb: 8,
    asleepDiskPerGbMonth: 0.15,
    snapshotGb: 0.15,
    snapshotPerGbMonth: 0.015,
    perWake: (4.5 + 0.36) / 1_000_000,
  },
  "cloudflare standard-1": {
    awakePerSecond: 4 * 0.0000025 + 8 * 0.00000007 + 0.5 * 0.2 * 0.00002,
    asleepDiskGb: 0,
    asleepDiskPerGbMonth: 0,
    snapshotGb: 0.15,
    snapshotPerGbMonth: 0.015,
    perWake: (4.5 + 0.36) / 1_000_000,
    flatPerMonth: 5,
  },
  "ec2 t4g.medium": {
    awakePerSecond: 0.0336 / 3600,
    asleepDiskGb: 10,
    asleepDiskPerGbMonth: 0.08,
    snapshotGb: 0.15,
    snapshotPerGbMonth: 0.023,
    perWake: (5 + 0.4) / 1_000_000,
  },
}

const TEAM = {
  chats: 10,
  days: 22,
  activeHours: 4,
  turnsPerActiveHour: 8,
  turnSeconds: 90,
}

function fill(workspace, megabytes, source) {
  const wanted = megabytes * 1024 * 1024
  let written = 0
  const walk = (folder, into) => {
    for (const entry of readdirSync(folder, { withFileTypes: true })) {
      if (written >= wanted) return
      const from = join(folder, entry.name)
      if (entry.isDirectory()) walk(from, into)
      else if (entry.isFile()) {
        const to = join(into, relative(source, from))
        mkdirSync(dirname(to), { recursive: true })
        cpSync(from, to)
        written += statSync(to).size
      }
    }
  }
  for (let round = 0; written < wanted; round += 1) {
    const before = written
    walk(source, join(workspace, `filled-${round}`))
    if (written === before) throw new Error(`${source} holds no files to fill from`)
  }
  if (process.getuid?.() === 0) execFileSync("chown", ["-R", "65534:65534", workspace])
  return written
}

function filledBytes(workspace) {
  let bytes = 0
  const walk = (folder) => {
    for (const entry of readdirSync(folder, { withFileTypes: true })) {
      const path = join(folder, entry.name)
      if (entry.isDirectory()) walk(path)
      else if (entry.isFile()) bytes += statSync(path).size
    }
  }
  for (const entry of readdirSync(workspace))
    if (entry.startsWith("filled-")) walk(join(workspace, entry))
  return bytes
}

async function held(client, conversationId, work) {
  const { executionTargets } = await import("@nessa/client")
  const text = `${STRESS.wait} ${randomUUID()}`
  await client.conversation.submit(client.conversation.prepare(conversationId, text))
  const mine = (view) => view.messages?.find((each) => each.userText === text)
  const running = await viewUntil(
    client,
    conversationId,
    (view) => mine(view)?.status === "running",
    60_000,
  )
  const target = executionTargets(running).find(
    (candidate) => candidate.executionId === mine(running)?.executionId,
  )
  if (!target) throw new Error("no turn held the sandbox awake for the fill")
  try {
    return work()
  } finally {
    await client.conversation.stop(target)
    await viewUntil(
      client,
      conversationId,
      (view) => mine(view)?.status !== "running",
      60_000,
    )
  }
}

async function turn(client, conversationId, label) {
  const text = `${STRESS.reply} ${label} ${randomUUID()}`
  const asked = Date.now()
  await client.conversation.submit(client.conversation.prepare(conversationId, text))
  const done = (view) =>
    view.messages?.some((each) => each.userText === text && each.status === "completed")
  const view = await viewUntil(client, conversationId, done, 180_000)
  if (!done(view))
    throw new Error(
      `the turn ${label} did not complete: ${JSON.stringify(view.unreadable ?? view.messages?.map((each) => each.status))}`,
    )
  return Date.now() - asked
}

async function measureSize(megabytes, wakes, source) {
  const scratch = mkdtempSync(join(tmpdir(), "nessa-wake-costs-"))
  const scenario = join(scratch, "stress.json")
  writeFileSync(scenario, JSON.stringify(stressScenario({ agent: SANDBOX_AGENT })))
  const { launch, wrapper } = runnerWrapper(scratch, "sandbox-wake-costs", scenario)
  const gateway = await startLocalGateway({
    stage: "ci",
    agent: SANDBOX_AGENT,
    port: await freePort(),
    instance: INSTANCE,
    agentArgv: launch.command.argv,
    stagedRuntime: launch.command.stagedRuntime,
    semanticArgs: launch.command.semanticArgs,
    model: launch.command.model,
    mcpServers: [],
    environment: {
      NESSA_SANDBOX_PROVIDER: "local-process",
      NESSA_SANDBOX_RUNNER: wrapper,
      NESSA_SANDBOX_MCP_STAND_IN: join(repoRoot, "target/debug/nessa-mcp-stand-in"),
      NESSA_SANDBOX_IDLE_SLEEP_MS: String(IDLE_MS),
      NESSA_SANDBOX_SWEEP_MS: "500",
    },
  })
  const sandboxes = join(gateway.directory, "ci", "instances", INSTANCE, "sandboxes")
  let client
  try {
    client = await connectClient(gateway, INSTANCE)
    const id = randomUUID()
    await client.conversation.create({ conversationId: id, agent: SANDBOX_AGENT })
    const coldMs = await turn(client, id, "first")
    const workspaceOf = async () => {
      const { sandbox } = await client.conversation.read(id)
      const [folder] = readdirSync(join(sandboxes, "instances")).filter((entry) =>
        entry.endsWith(`-g${sandbox.generation}`),
      )
      return join(sandboxes, "instances", folder, "fs", "workspace")
    }
    const first = await workspaceOf()
    const bytes = await held(client, id, () => fill(first, megabytes, source))
    log(`${megabytes} MB: filled ${bytes} bytes, first wake and turn ${coldMs} ms`)
    const wakeAndTurn = []
    const warmTurn = []
    for (let wake = 0; wake < wakes; wake += 1) {
      await turn(client, id, `before sleep ${wake}`)
      const slept = await viewUntil(
        client,
        id,
        (view) => view.sandbox?.state === "asleep",
        300_000,
      )
      if (slept.sandbox?.state !== "asleep")
        throw new Error(`the sandbox never slept: ${JSON.stringify(slept.sandbox)}`)
      wakeAndTurn.push(await turn(client, id, `wake ${wake}`))
      const restored = filledBytes(await workspaceOf())
      if (restored !== bytes)
        throw new Error(
          `wake ${wake} restored ${restored} of the ${bytes} bytes the workspace was filled with`,
        )
      warmTurn.push(await turn(client, id, `warm ${wake}`))
      await sleep(50)
    }
    const measures = sandboxMeasures(gateway.log())
    const seconds = (measure, phase = null) =>
      measures
        .filter((each) => each.measure === measure && each.phase === phase)
        .map((each) => each.value)
    const spread = (list, scale = 1) => ({
      n: list.length,
      p50: quantile(list, 0.5) * scale,
      p95: quantile(list, 0.95) * scale,
    })
    return {
      megabytes,
      workspaceBytes: bytes,
      wakes,
      firstWakeAndTurnMs: coldMs,
      providerStartMs: spread(
        seconds("nessa.sandbox.wake.duration", "provider_start").slice(1),
        1000,
      ),
      helloMs: spread(seconds("nessa.sandbox.wake.duration", "hello").slice(1), 1000),
      runnerSetupMs: spread(
        seconds("nessa.sandbox.wake.duration", "runner_setup").slice(1),
        1000,
      ),
      restoreMs: spread(seconds("nessa.sandbox.wake.duration", "restore").slice(1), 1000),
      dialMs: spread(seconds("nessa.sandbox.wake.duration", "dial").slice(1), 1000),
      adoptMs: spread(seconds("nessa.sandbox.wake.duration", "adopt").slice(1), 1000),
      wakeAndTurnMs: spread(wakeAndTurn),
      warmTurnMs: spread(warmTurn),
      snapshotMs: spread(seconds("nessa.sandbox.snapshot.duration"), 1000),
      snapshotBytes: spread(seconds("nessa.sandbox.snapshot.bytes")),
    }
  } finally {
    client?.close()
    const left = recordedRunners(sandboxes)
    await gateway.stop().catch(() => {})
    for (const pid of left.filter(alive)) process.kill(pid, "SIGKILL")
    rmSync(scratch, { recursive: true, force: true })
    if (existsSync(gateway.directory))
      rmSync(gateway.directory, { recursive: true, force: true })
  }
}

function costs(seed) {
  const trace = poissonTrace({ ...TEAM, seed })
  const rows = []
  for (const minutes of [1, 2, 5, 15]) {
    const replayed = replayAll(trace, {
      idleAfterSeconds: minutes * 60,
      wakeSeconds: 5,
      sleepSeconds: 5,
    })
    const perMonth = Object.fromEntries(
      Object.entries(PRICES).map(([provider, price]) => [
        provider,
        Math.round(cost({ ...replayed, chats: TEAM.chats, days: 30 }, price) * 100) / 100,
      ]),
    )
    rows.push({
      idleAfterMinutes: minutes,
      awakeHoursPerChatDay:
        Math.round((replayed.awakeSeconds / 3600 / TEAM.chats / TEAM.days) * 100) / 100,
      wakesPerChatDay: Math.round((replayed.wakes / TEAM.chats / TEAM.days) * 10) / 10,
      turnsThatWaitForAWake:
        Math.round((replayed.turnsThatWaited / replayed.turns) * 1000) / 1000,
      dollarsPerTeamMonth: perMonth,
    })
  }
  return { team: TEAM, seed, rows }
}

const result = { check: "sandbox-wake-costs", wakeLatency: [], cost: null, failures: [] }
let status = 0
try {
  result.cost = costs(Number(values.seed))
  if (!values["cost-only"])
    for (const megabytes of values.sizes.split(",").map(Number))
      result.wakeLatency.push(
        await measureSize(megabytes, Number(values.wakes), values.source),
      )
} catch (error) {
  result.failures.push(String(error?.stack ?? error))
  status = 1
}
const text = `${JSON.stringify(result, null, 2)}\n`
if (values.out) writeFileSync(values.out, text)
else process.stdout.write(text)
process.exit(status)
