#!/usr/bin/env node
import { execFileSync, spawnSync } from "node:child_process"
import { existsSync, readFileSync, realpathSync } from "node:fs"
import { dirname, join, resolve } from "node:path"
import { fileURLToPath } from "node:url"

import {
  AGENTS,
  agentIsSettled,
  installHarness,
  installedAgents,
  namespaceRoot,
} from "./dev-agent-config.mjs"
import { buildDevGateway } from "./dev-server.mjs"
import { gatewayPort, selectedPort } from "./gateway-port.mjs"

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..")

function checkStage(stage) {
  try {
    gatewayPort(stage)
  } catch {
    fail(
      `"${stage}" is not a stage.`,
      "Stages are named in protocol/defaults/gateway-ports.json.",
      "  just start        # dev",
      "  just start prod",
    )
  }
  return stage
}

function say(line) {
  process.stderr.write(`→ ${line}\n`)
}

function fail(...lines) {
  process.stderr.write(`\n${lines.join("\n")}\n\n`)
  process.exit(1)
}

function checkHarness() {
  for (const name of Object.keys(AGENTS)) {
    if (existsSync(join(root, AGENTS[name].entry))) {
      say(`${name} runtime installed`)
      continue
    }
    say(`${name} runtime missing; running ${installHarness(name)}`)
    try {
      execFileSync("npm", ["ci", "--omit=dev"], {
        stdio: "inherit",
        cwd: join(root, AGENTS[name].harness),
      })
    } catch {}
    say(
      existsSync(join(root, AGENTS[name].entry))
        ? `${name} runtime installed`
        : `${name} runtime still missing; the gateway will be configured without it`,
    )
  }

  if (installedAgents(root).length === 0) {
    fail(
      "No agent runtime is installed, so the gateway would have no agent to talk to.",
      ...Object.keys(AGENTS).map((name) => `${name} belongs at ${AGENTS[name].entry}`),
      "",
      "Install at least one, then start again:",
      ...Object.keys(AGENTS).map((name) => `  ${installHarness(name)}`),
    )
  }
}

function checkAgent(stage) {
  const namespace = namespaceRoot({ ...process.env, NESSA_STAGE: stage })
  const configPath = join(namespace, "config.json")
  const settled = () => {
    if (!existsSync(configPath)) return false
    try {
      return agentIsSettled(JSON.parse(readFileSync(configPath, "utf8")))
    } catch {
      return false
    }
  }
  if (settled()) {
    say(`agent configured in ${configPath}`)
    return
  }
  say(`no agent in ${configPath}; writing one`)
  const wrote = spawnSync(
    process.execPath,
    [join(root, "scripts/dev-agent-config.mjs")],
    {
      stdio: "inherit",
      env: { ...process.env, NESSA_STAGE: stage },
    },
  )
  if (wrote.status !== 0 || !settled()) {
    fail(
      `The gateway would start without an agent, and nothing could be sent to it.`,
      `It reads ${configPath}, which has no usable "agent" section.`,
      "",
      "Write one, then start again:",
      `  NESSA_STAGE=${stage}${process.env.NESSA_INSTANCE ? ` NESSA_INSTANCE=${process.env.NESSA_INSTANCE}` : ""} node scripts/dev-agent-config.mjs`,
    )
  }
  say(`agent written to ${configPath}`)
}

function checkServer() {
  say("building the gateway, so nothing waits on a compile")
  try {
    buildDevGateway({
      root,
      environment: process.env,
      platform: process.platform,
      run: execFileSync,
      report: (line) => process.stderr.write(`${line}\n`),
    })
  } catch {
    fail(
      "The gateway could not be built, so there is nothing to start.",
      "The compiler's own output is above.",
      "",
      "  cargo build -p nessa-server",
    )
  }
  say("building the app host, so installed apps can open")
  try {
    execFileSync(
      "cargo",
      ["build", "-p", "nessa-app", "--no-default-features", "--bin", "nessa-app-host"],
      { stdio: "inherit", cwd: root },
    )
  } catch {
    fail(
      "The app host could not be built, so installed apps could not open.",
      "The compiler's own output is above.",
      "",
      "  cargo build -p nessa-app --no-default-features --bin nessa-app-host",
    )
  }
}

function main() {
  const stage = checkStage((process.argv[2] ?? "dev").trim())
  const instance = process.env.NESSA_INSTANCE
  say(
    `stage ${stage}${instance ? `, instance ${instance}` : ""}, gateway :${selectedPort()}`,
  )
  checkHarness()
  checkAgent(stage)
  checkServer()
}

if (
  process.argv[1] &&
  realpathSync(process.argv[1]) === realpathSync(fileURLToPath(import.meta.url))
) {
  main()
}
