#!/usr/bin/env node
/**
 * End-to-end: real gateway, real ACP harness subprocess, real message.
 *
 * Drives the whole path a panel takes — provision, connect, create a
 * conversation, send text, poll the view — against the vendor binary rather
 * than a fixture, for `E2E_AGENT` or else the first described agent that
 * keeps its own sign-in in a folder and whose adapter the bundle ships.
 * Reports exactly how far it got.
 */
import { spawn, spawnSync } from "node:child_process"
import { setTimeout as sleep } from "node:timers/promises"
import {
  mkdtempSync,
  readFileSync,
  writeFileSync,
  mkdirSync,
  chmodSync,
  existsSync,
} from "node:fs"
import { dirname, join } from "node:path"
import { fileURLToPath } from "node:url"
import { randomUUID } from "node:crypto"
import { PROMPT, verdict } from "./e2e-verdict.mjs"
import described from "../protocol/defaults/agents-described.json" with { type: "json" }

const root = join(dirname(fileURLToPath(import.meta.url)), "..")
const port = Number(process.env.E2E_PORT ?? 7430)
const runnable = described.agents.filter(
  (each) => each.bundledEntry && each.bundledModel && each.folderVariable,
)
const chosen = process.env.E2E_AGENT
  ? runnable.find((each) => each.name === process.env.E2E_AGENT)
  : runnable.find((each) => each.credential === "native")
if (!chosen) {
  console.error(
    `no bundled agent with a folder sign-in named ${process.env.E2E_AGENT ?? ""}`,
  )
  process.exit(1)
}
const agent = chosen.name
const harnessFolder = join(
  "crates/nessa-sdk/harnesses",
  chosen.bundledEntry.split("/")[0],
)
const harness = join(root, harnessFolder, "node_modules")
const directory = mkdtempSync(`/tmp/nessa-e2e-${agent}-`)
const workspace = join(directory, "workspace")
mkdirSync(workspace)
const signInHome = join(directory, `${agent}-home`)
mkdirSync(signInHome)

const model = process.env.E2E_MODEL ?? chosen.bundledModel
const command = process.execPath
const args = [join(root, "crates/nessa-sdk/harnesses", chosen.bundledEntry)]

// The harness is installed, not committed, so a fresh checkout has none. Said
// here rather than left to the gateway, which can only report that a file it
// was pointed at does not exist — true, and no help at all in finding out why.
if (!existsSync(args[0])) {
  console.error(
    `no ACP harness at ${args[0]}\n` +
      `install it first: (cd ${harnessFolder} && npm install)`,
  )
  process.exit(1)
}

// Beside auth/, not at the top of the data directory, and readable by this user
// alone: the gateway refuses local storage any wider than that.
const configPath = join(directory, "ci", "instances", `e2e-${agent}`, "config.json")
const config = {
  agents: {
    catalog: join(root, "crates/nessa-sdk/data/models.json"),
    workspace,
    selected: agent,
    runtimes: { [agent]: { command, args, model, toolsEnabled: true } },
  },
}

const env = {
  ...process.env,
  NESSA_STAGE: "ci",
  NESSA_PORT: String(port),
  NESSA_DATA_DIR: directory,
  NESSA_INSTANCE: `e2e-${agent}`,
  [chosen.folderVariable]: signInHome,
  // The gateway clears the agent's environment and forwards only a named set,
  // PATH among them. The ACP adapter shells out to the `codex` binary, which
  // lives in the harness, so it has to be findable on that PATH.
  PATH: `${join(harness, ".bin")}:${process.env.PATH}`,
}

const step = (name, detail) => console.log(`[${name}] ${detail}`)

/**
 * How many one-second reads the answer gets before the run is a failure.
 *
 * Running out is a failure and not a quiet ending: a gateway that admits the
 * request and never produces an answer is exactly the outage this script exists
 * to catch, and an exit status of zero for it would make every future run
 * meaningless.
 */
const POLLS = Number(process.env.E2E_POLLS ?? 60)

const init = spawnSync(
  "cargo",
  [
    "run",
    "-q",
    "-p",
    "nessa-server",
    "--",
    "auth",
    "init",
    "--local",
    "--owner-token-file",
    join(directory, "owner.token"),
  ],
  { cwd: root, env, encoding: "utf8" },
)
if (init.status !== 0) throw new Error(`provisioning failed: ${init.stderr}`)
writeFileSync(configPath, JSON.stringify(config, null, 2))
// Not writeFileSync's mode, which umask still widens.
chmodSync(configPath, 0o600)
step("provision", `owner credential issued; config at ${configPath}`)

const server = spawn("cargo", ["run", "-q", "-p", "nessa-server", "--", "server"], {
  cwd: root,
  env,
  stdio: ["ignore", "pipe", "pipe"],
})
const serverLog = []
for (const stream of [server.stdout, server.stderr])
  stream.on("data", (c) => serverLog.push(c.toString()))

let failed = false
try {
  for (let i = 0; ; i += 1) {
    try {
      if ((await fetch(`http://127.0.0.1:${port}/health`)).ok) break
    } catch {}
    if (i > 120) throw new Error(`server never became healthy:\n${serverLog.join("")}`)
    await sleep(250)
  }
  step("gateway", `healthy on 127.0.0.1:${port}`)

  const { NessaClient } = await import("@nessa/client")
  const client = await NessaClient.connect({
    stage: "ci",
    url: `ws://127.0.0.1:${port}`,
    role: "surface",
    surface: { kind: "panel", instance: "e2e" },
    client: { id: "e2e", version: "0.1.0", platform: "node" },
    profile: "product",
    auth: { credential: readFileSync(join(directory, "owner.token"), "utf8").trim() },
  })
  step("connect", "panel authenticated over /session")

  const id = randomUUID()
  const created = await client.conversation.create({ conversationId: id, agent })
  step("create", `conversation on "${agent}": ${JSON.stringify(created)}`)

  const view = await client.conversation.read(id)
  step("runtime", JSON.stringify(view.runtime ?? null))

  const sent = await client.conversation.submit(client.conversation.prepare(id, PROMPT))
  step("send", `admitted: ${JSON.stringify(sent)}`)

  let last = null
  let answered = false
  for (let i = 0; i < POLLS; i += 1) {
    await sleep(1000)
    last = await client.conversation.read(id)
    const answer = verdict(last)
    // A turn that ended badly ends the run here, rather than being polled past
    // until the deadline reports the wrong reason for the wrong thing.
    if (answer.state === "failed") throw new Error(answer.detail)
    if (answer.state === "answered") {
      step("RESPONSE", JSON.stringify(answer.reply))
      answered = true
      break
    }
    if (i % 10 === 9)
      step("poll", `${i + 1}s: ${answer.detail}, ${last.pending.length} pending`)
  }
  if (!answered)
    throw new Error(
      `no completed answer within ${POLLS}s; last turn: ` +
        JSON.stringify(last?.messages.map((message) => message.status) ?? null),
    )
  step("final-view", JSON.stringify(last, null, 2).slice(0, 4000))
  client.close()
} catch (error) {
  failed = true
  console.error("[FAILED]", error?.stack ?? error)
} finally {
  console.log("\n===== SERVER LOG =====\n" + serverLog.join("").slice(-8000))
  server.kill("SIGTERM")
  await sleep(1500)
  if (server.exitCode === null) server.kill("SIGKILL")
  console.log(`\n[artifacts] ${directory}`)
}
process.exit(failed ? 1 : 0)
