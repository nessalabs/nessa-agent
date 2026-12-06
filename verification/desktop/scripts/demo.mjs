#!/usr/bin/env node
import { spawnSync } from "node:child_process"
import { mkdtempSync, rmSync, writeFileSync } from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { createInterface } from "node:readline"
import { inspect, parseArgs } from "node:util"
import { register } from "tsx/esm/api"
import { demoScenario } from "../../../scripts/mcp-test-server/scenarios/demo.mjs"
import {
  DEMO_AGENTS,
  DEMO_SIZES,
  DemoRefusal,
  demoCounts,
  demoPlan,
  demoSpec,
} from "./lib/demo-plan.mjs"
import { seedDemo, seedTour, withoutGitPlaces } from "./lib/demo-seed.mjs"
import { openWindow } from "./lib/demo-window.mjs"
import { startGatewayStack } from "./lib/gateway-stack.mjs"
import { repoRoot } from "./lib/server.mjs"

register()

const DAY_SECONDS = 24 * 60 * 60

const HELP = `Usage: pnpm demo [options]

Starts a gateway whose agents are the scripted agent, fills it with made-up
projects and chats from a seed, and prints a sign-in link to the window it
serves. Its vault is set up and held open with a throwaway passphrase, so no
window asks for one. A "UI tour" project holds one chat for each thing a chat
can show: a branch with changes, a plan in the tray, an open question, a
permission request, a report in Outputs, a retry, a table, a failure and a
usage limit. Everything lives in a temporary folder that goes when it stops.

  --size <name>        ${Object.entries(DEMO_SIZES)
    .map(
      ([name, size]) =>
        `${name} (${size.projects} projects, ${size.chats[0]}-${size.chats[1]} chats each, ${size.loose} loose, ${size.longTurns}-turn chat)`,
    )
    .join("\n                       ")}
                       Default medium.
  --seed <n>           The plan's seed (default 1). The same seed gives the same demo.
  --long-turns <n>     Turns in the long chat, 0 or more.
  --projects <n>       Projects (channels).
  --chats <n>          Chats in each project.
  --tasks <n>          Tasks in each project (some with sub-tasks, some done).
  --chat-turns <n>     Most turns in each ordinary chat.
  --loose <n>          Chats outside any project.
  --agents <list>      Comma-separated, from ${DEMO_AGENTS.join(", ")} (default both).
  --parallel <n>       Chats seeded at once (default 4).
  --window             Also open the desktop app's own window on the demo, a dev
                       build at the gateway's stage with settings of its own.
                       The first build takes minutes. Closing it ends the demo.

Press Enter for a new sign-in link (each works once).
Ctrl-C stops the gateway and removes its folder; a second Ctrl-C waits for that.`

const flags = {
  size: { type: "string", default: "medium" },
  seed: { type: "string", default: "1" },
  "long-turns": { type: "string" },
  projects: { type: "string" },
  chats: { type: "string" },
  tasks: { type: "string" },
  "chat-turns": { type: "string" },
  loose: { type: "string" },
  agents: { type: "string", default: DEMO_AGENTS.join(",") },
  parallel: { type: "string", default: "4" },
  window: { type: "boolean", default: false },
  help: { type: "boolean", default: false },
}

const INTERRUPTED = Symbol("interrupted")
const INTERRUPTED_STATUS = 130
const SIGNALS = ["SIGINT", "SIGTERM", "SIGHUP"]

const number = (text) => (text === undefined ? undefined : Number(text))

function specFrom(values) {
  const overrides = Object.fromEntries(
    [
      ["longTurns", values["long-turns"]],
      ["projects", values.projects],
      ["chats", values.chats],
      ["tasks", values.tasks],
      ["chatTurns", values["chat-turns"]],
      ["loose", values.loose],
    ]
      .filter(([, value]) => value !== undefined)
      .map(([key, value]) => [key, number(value)]),
  )
  return demoSpec({
    size: values.size,
    seed: number(values.seed),
    agents: values.agents.split(",").map((agent) => agent.trim()),
    ...overrides,
  })
}

function signInLink(gateway) {
  const printed = spawnSync(
    gateway.executable,
    ["web", "link", "--credential-file", gateway.token],
    { env: gateway.environment, encoding: "utf8", timeout: 30_000 },
  )
  if (printed.status !== 0)
    throw new Error(`nessa web link failed: ${printed.stderr.trim() || printed.status}`)
  return printed.stdout.trim()
}

async function run() {
  const { values } = parseArgs({ options: flags, strict: true })
  if (values.help) {
    process.stdout.write(`${HELP}\n`)
    return 0
  }
  const parallel = number(values.parallel)
  if (!Number.isInteger(parallel) || parallel < 1 || parallel > 16)
    throw new DemoRefusal("parallel", "a whole number from 1 to 16")
  const spec = specFrom(values)
  const plan = demoPlan(spec)
  const counts = demoCounts(plan)
  process.stderr.write(
    `demo ${spec.size}, seed ${spec.seed}: ${counts.projects} projects, ${counts.tasks} tasks, ${counts.chats} chats, ${counts.turns} turns\n`,
  )
  let interrupted = false
  let asked
  const interrupt = new Promise((resolve) => {
    asked = () => {
      interrupted = true
      resolve(INTERRUPTED)
    }
  })
  for (const signal of SIGNALS) process.on(signal, asked)
  const kept = withoutGitPlaces(process.env)
  for (const key of Object.keys(process.env))
    if (!Object.hasOwn(kept, key)) delete process.env[key]
  const folder = mkdtempSync(join(tmpdir(), "nessa-demo-"))
  const scenario = join(folder, "scenario.json")
  writeFileSync(scenario, JSON.stringify(demoScenario()))
  let stack
  let input
  let desktop
  try {
    stack = await startGatewayStack(
      { agent: spec.agents[0], mode: "dev", verbose: false },
      "demo",
      {
        as: "panel",
        scenario,
        others: spec.agents.slice(1),
        web: true,
        vault: true,
        holdsAsks: true,
        reviewWaitSeconds: DAY_SECONDS,
      },
    )
    if (interrupted) return INTERRUPTED_STATUS
    const report = (line) => process.stderr.write(`${line}\n`)
    const started = performance.now()
    const seeding = seedDemo(stack.client, plan, { parallel, report }).then(
      async (seeded) => {
        try {
          const tour = await seedTour(stack.client, {
            scratch: folder,
            agents: spec.agents,
          })
          report(`seeded the UI tour: ${tour.chats.length} chats`)
          tour.notes.forEach(report)
        } catch (error) {
          report(`the UI tour stopped part way: ${error.message}`)
        }
        return { ...seeded, ms: performance.now() - started }
      },
    )
    seeding.catch(() => {})
    const seeded = await Promise.race([seeding, interrupt])
    if (seeded === INTERRUPTED) return INTERRUPTED_STATUS
    process.stderr.write(
      `seeded in ${Math.round(seeded.ms / 1000)} s. Open the window:\n`,
    )
    process.stdout.write(`${signInLink(stack.gateway)}\n`)
    if (values.window) {
      process.stderr.write("opening the desktop app's window on it…\n")
      desktop = openWindow(stack.gateway, folder, repoRoot)
    }
    input = createInterface({ input: process.stdin })
    input.on("line", () => {
      try {
        process.stdout.write(`${signInLink(stack.gateway)}\n`)
      } catch (error) {
        process.stderr.write(`${error.message}\n`)
      }
    })
    // Quitting the window ends the demo, the same as Ctrl-C.
    await Promise.race([interrupt, desktop?.exited ?? interrupt])
    return 0
  } finally {
    input?.close()
    await desktop?.close()
    try {
      await stack?.close()
    } finally {
      rmSync(folder, { recursive: true, force: true })
      for (const signal of SIGNALS) process.off(signal, asked)
    }
  }
}

run().then(
  (status) => process.exit(status),
  (error) => {
    process.stderr.write(
      `${error instanceof DemoRefusal ? "refused" : "failed"}: ${error.message}${error.cause === undefined ? "" : `\n  because: ${inspect(error.cause, { depth: 4 })}`}\n`,
    )
    process.exit(error instanceof DemoRefusal ? 2 : 1)
  },
)
