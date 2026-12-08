/**
 * AGENT-003 (a) and (c): what each agent is started with and told, and what
 * the gateway says about it, captured against a real gateway with the
 * scripted agent standing in for each harness.
 *
 *   node verification/agents/golden-capture.mjs          compare with golden/
 *   node verification/agents/golden-capture.mjs --write  replace golden/
 *
 * Per agent it starts a signed-out gateway whose runtime is the scripted
 * agent wrapped by `acp-launch-recorder.mjs`, then walks the opening paths
 * the product socket can reach: the warm-up at start, a first turn, a turn
 * after each model and approval preset the gateway lists, a fork, a turn
 * after a restart, and deleting the conversation. Every process the gateway
 * starts is recorded (argv, environment, every frame), normalised so that
 * paths, ids, ports and times do not differ between runs, and grouped by the
 * step that started it. The list of combinations walked is part of the
 * golden, so dropping one changes it.
 */
import { randomUUID } from "node:crypto"
import {
  existsSync,
  mkdtempSync,
  readFileSync,
  readdirSync,
  rmSync,
  writeFileSync,
} from "node:fs"
import { tmpdir } from "node:os"
import { dirname, join } from "node:path"
import { setTimeout as sleep } from "node:timers/promises"
import { fileURLToPath } from "node:url"

import {
  repoRoot,
  SERVER,
  serverScript,
  startLocalGateway,
} from "../../scripts/mcp-test-server/local-gateway.mjs"
import { TEXT_REPLY_SCENARIO } from "../../scripts/mcp-test-server/scenarios.mjs"
import { turnEnded } from "../../scripts/mcp-test-server/evidence.mjs"
import { connectClient, scriptedLaunch } from "../desktop/scripts/lib/gateway-stack.mjs"
import { freePort } from "../desktop/scripts/lib/server.mjs"

const here = dirname(fileURLToPath(import.meta.url))
const goldenDirectory = join(here, "golden")
const AGENTS = ["claude", "codex", "opencode", "kiro", "antigravity"]
const INSTANCE = "golden"
/** The key a keyed agent is started with, a placeholder the scripted agent never uses. */
const KEYED = { opencode: "OPENCODE_API_KEY", kiro: "KIRO_API_KEY" }

/** Replace what differs between runs with stable placeholders. */
export function firstDifference(kept, captured) {
  const was = kept.split("\n")
  const now = captured.split("\n")
  let line = 0
  while (line < was.length && line < now.length && was[line] === now[line]) line += 1
  const near = (lines) => lines.slice(Math.max(0, line - 3), line + 4).join("\n")
  return `  first difference at line ${line + 1}\n--- kept\n${near(was)}\n+++ captured\n${near(now)}`
}

export function normaliser(roots) {
  const ids = new Map()
  const stable = (kind, value) => {
    const key = `${kind}:${value}`
    if (!ids.has(key))
      ids.set(
        key,
        `<${kind}-${[...ids.keys()].filter((k) => k.startsWith(`${kind}:`)).length + 1}>`,
      )
    return ids.get(key)
  }
  const text = (value) => {
    let out = value
    for (const [root, name] of roots) out = out.split(root).join(name)
    out = out.replace(
      /\b[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}\b/gi,
      (id) => stable("id", id.toLowerCase()),
    )
    out = out.split(tmpdir()).join("<tmp>")
    out = out.replace(/<tmp>\/nessa-agent-[A-Za-z0-9]{6}/g, (home) =>
      stable("agent-home", home),
    )
    out = out.replace(/\b[a-z]+_[0-9a-f]{16,}\b/g, (id) => stable("ref", id))
    out = out.replace(/\b[0-9a-f]{16,}\b/g, (hex) => stable("hex", hex))
    out = out.replace(/\b\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}(\.\d+)?Z\b/g, "<time>")
    out = out.replace(/127\.0\.0\.1:\d+/g, "127.0.0.1:<port>")
    out = out.replace(/\b(conv|exec|req|turn|msg|sess)[_-][A-Za-z0-9_-]{6,}\b/g, (id) =>
      stable("ref", id),
    )
    return out
  }
  const walk = (value, key) => {
    if (typeof value === "string") return text(value)
    if (typeof value === "number" && /(At|Ms|ms|Time|time)$/.test(key ?? ""))
      return "<number>"
    if (Array.isArray(value)) return value.map((item) => walk(item, key))
    if (value && typeof value === "object")
      return Object.fromEntries(
        Object.entries(value).map(([k, v]) => [text(k), walk(v, k)]),
      )
    return value
  }
  return walk
}

const HOST_ENVIRONMENT = [
  "PATH",
  "TMPDIR",
  "RUST_LOG",
  "DBUS_SESSION_BUS_ADDRESS",
  "XDG_RUNTIME_DIR",
]

/** How a process was started, as the golden keeps it. */
function launchRecord(launch, normalise) {
  const environment = Object.fromEntries(
    Object.entries(launch.environment).map(([name, value]) => [
      name,
      HOST_ENVIRONMENT.includes(name) ? "<host>" : value,
    ]),
  )
  return normalise({ argv: launch.argv, environment })
}

/**
 * What every recorded process logged since the last call: a process seen for
 * the first time brings its launch, and each brings its new frames. Processes
 * are numbered in the order they started.
 */
function recorded(directory, logs, normalise) {
  const names = readdirSync(directory).filter((name) => name.startsWith("launches-"))
  const kept = []
  const started = []
  for (const name of names) {
    const log = logs.get(name) ?? { read: 0 }
    const lines = readFileSync(join(directory, name), "utf8")
      .split("\n")
      .filter(Boolean)
      .map((line) => JSON.parse(line))
    const fresh = lines.slice(log.read)
    log.read = lines.length
    if (!logs.has(name)) {
      logs.set(name, log)
      const [first, ...rest] = fresh
      started.push({ log, launch: first, frames: rest })
    } else if (fresh.length > 0) kept.push({ log, frames: fresh })
  }
  const order = ({ launch }) =>
    JSON.stringify(launch).replace(/nessa-agent-[A-Za-z0-9]{6}/g, "")
  const launched = started
    .sort((a, b) => order(a).localeCompare(order(b)))
    .map((entry) => ({ ...entry, launch: launchRecord(entry.launch, normalise) }))
  let next = logs.size - started.length
  for (const entry of launched) entry.log.process = ++next
  const frames = (lines) =>
    lines.map(({ direction, frame, text }) =>
      normalise({ direction, ...(frame ? { frame } : { text }) }),
    )
  return [
    ...kept.map(({ log, frames: lines }) => ({
      process: log.process,
      frames: frames(lines),
    })),
    ...launched.map(({ log, launch, frames: lines }) => ({
      process: log.process,
      launch,
      frames: frames(lines),
    })),
  ].sort((a, b) => a.process - b.process)
}

async function settle(client, conversationId, before) {
  for (let i = 0; i < 120; i += 1) {
    await sleep(500)
    const view = await client.conversation.read(conversationId)
    const turn = view.messages[before]
    if (turn && turnEnded(turn.status)) return turn.status
  }
  throw new Error(`the turn in ${conversationId} did not end`)
}

async function turn(client, conversationId, text) {
  const before = (await client.conversation.read(conversationId)).messages.length
  await client.conversation.submit(client.conversation.prepare(conversationId, text))
  return settle(client, conversationId, before)
}

/** Whether the gateway applied a change, or the code it refused it with. */
async function answered(change) {
  try {
    await change()
    return "applied"
  } catch (error) {
    if (typeof error?.code === "string") return `refused ${error.code}`
    throw error
  }
}

async function quiet() {
  await sleep(1_500)
}

async function capture(agent) {
  const work = mkdtempSync(join(tmpdir(), `nessa-golden-${agent}-`))
  const recordings = join(work, "launches")
  const launch = scriptedLaunch(agent, {
    scenario: TEXT_REPLY_SCENARIO,
    launch: recordings,
  })
  const gateway = await startLocalGateway({
    agent,
    port: await freePort(),
    instance: INSTANCE,
    agentArgv: launch.command.argv,
    stagedRuntime: launch.command.stagedRuntime,
    semanticArgs: launch.command.semanticArgs,
    model: launch.command.model,
    path: launch.command.path,
    mcpServers: [{ name: SERVER, command: process.execPath, args: [serverScript] }],
    signedOut: true,
    environment: KEYED[agent] ? { [KEYED[agent]]: "golden-fixture-placeholder" } : {},
  })
  const normalise = normaliser([
    [gateway.directory, "<gateway>"],
    [work, "<work>"],
    [repoRoot, "<repo>"],
    [process.execPath, "<node>"],
  ])
  const logs = new Map()
  const steps = []
  const step = (name) =>
    steps.push({ step: name, processes: recorded(recordings, logs, normalise) })
  let client
  try {
    client = await connectClient(gateway, INSTANCE)
    const listed = await client.agents.list()
    const readiness = await fetch(`${gateway.url}/onboarding/agents`).then(
      async (response) => ({
        status: response.status,
        body: await response.json().catch(() => null),
      }),
    )
    await quiet()
    step("start")
    const conversationId = randomUUID()
    await client.conversation.create({ conversationId, agent })
    const firstStatus = await turn(client, conversationId, "hello")
    await quiet()
    step("first-turn")
    const entry = listed.agents.find((each) => each.agent === agent)
    const walked = []
    for (const model of (entry?.models ?? []).slice(0, 2)) {
      const modelSet = await answered(() =>
        client.conversation.setModel(conversationId, model.modelId),
      )
      for (const { id: mode } of model.approvalModes) {
        const modeSet = await answered(() =>
          client.conversation.setApprovalMode(conversationId, mode),
        )
        const status = await turn(
          client,
          conversationId,
          `model ${model.modelId} ${mode}`,
        )
        await quiet()
        walked.push({
          model: model.modelId,
          modelSet,
          approvalMode: mode,
          modeSet,
          status,
        })
        step(`model ${model.modelId} approval ${mode}`)
      }
    }
    const forkId = randomUUID()
    await client.conversation.fork(conversationId, { conversationId: forkId })
    await turn(client, forkId, "in the fork")
    await quiet()
    step("fork")
    await client.close()
    client = null
    await gateway.restart("SIGTERM")
    client = await connectClient(gateway, INSTANCE)
    const resumedStatus = await turn(client, conversationId, "after restart")
    await quiet()
    step("resume")
    await client.conversation.delete(conversationId)
    await quiet()
    step("delete")
    return normalise({
      agent,
      combinations: walked,
      firstStatus,
      resumedStatus,
      agentsList: listed,
      onboardingAgents: readiness,
      steps,
    })
  } catch (error) {
    error.message = `${agent}: ${error.message}`
    throw error
  } finally {
    try {
      await client?.close()
    } finally {
      await gateway.stop()
      rmSync(work, { recursive: true, force: true })
    }
  }
}

async function main(argv) {
  const write = argv.includes("--write")
  const only = argv.filter((arg) => !arg.startsWith("--"))
  const differences = []
  for (const agent of only.length ? only : AGENTS) {
    const captured = `${JSON.stringify(await capture(agent), null, 2)}\n`
    const file = join(goldenDirectory, `process-${agent}.json`)
    if (write) writeFileSync(file, captured)
    else if (!existsSync(file) || readFileSync(file, "utf8") !== captured) {
      writeFileSync(`${file}.now`, captured)
      differences.push(
        `${file} differs; today's capture is in ${file}.now`,
        firstDifference(existsSync(file) ? readFileSync(file, "utf8") : "", captured),
      )
    }
  }
  if (differences.length) {
    process.stderr.write(`${differences.join("\n")}\n`)
    process.exitCode = 1
  }
}

if (process.argv[1] === fileURLToPath(import.meta.url)) await main(process.argv.slice(2))
