import { execFileSync, spawnSync } from "node:child_process"
import { createHash, randomBytes, randomUUID } from "node:crypto"
import { existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs"
import { tmpdir } from "node:os"
import { dirname, join } from "node:path"
import { setTimeout as sleep } from "node:timers/promises"
import {
  STRESS,
  stressScenario,
} from "../../../../scripts/mcp-test-server/scenarios/stress.mjs"
import { CELL, startHostedCell } from "../lib/hosted-cell.mjs"
import { startReplicaPair, viewUntil } from "../lib/replica-pair.mjs"
import {
  SANDBOX_AGENT,
  alive,
  recordedRunners,
  runnerBinary,
  runnerWrapper,
} from "../lib/sandbox-gateway.mjs"

export const pair = { needs: [] }

const INSTANCE = "sandbox-hosted-boat"
const MARKER = "kept-across-a-boat-sleep.txt"
const IDLE_MS = 2_000

const suffix = (deployment) => deployment.replaceAll("-", "_")
const fingerprint = (key) =>
  `sha256:${createHash("sha256").update(key).digest("hex").slice(0, 16)}`

function audited(postgres, deployment) {
  return execFileSync(
    "psql",
    [
      postgres,
      "-v",
      "ON_ERROR_STOP=1",
      "-qAt",
      "-c",
      `SELECT json_build_object('initiator', initiator, 'fields', fields) FROM "a_${suffix(deployment)}".audit_events WHERE kind='deployment.boat_key_set' ORDER BY sequence`,
    ],
    { stdio: "pipe", encoding: "utf8" },
  )
    .split("\n")
    .filter(Boolean)
    .map((row) => JSON.parse(row))
}

function dumped(postgres, deployment) {
  return execFileSync(
    "pg_dump",
    ["--no-owner", "-n", `*_${suffix(deployment)}`, postgres],
    {
      stdio: "pipe",
      encoding: "utf8",
      maxBuffer: 256 * 1024 * 1024,
    },
  )
}

async function until(check, ms) {
  const end = Date.now() + ms
  do {
    const seen = await check()
    if (seen) return seen
    await sleep(200)
  } while (Date.now() < end)
  return null
}

async function turn(client, conversationId, text, ms) {
  await client.conversation.submit(client.conversation.prepare(conversationId, text))
  const done = (message) => message.userText === text && message.status === "completed"
  const view = await viewUntil(
    client,
    conversationId,
    (each) => each.messages?.some(done),
    ms,
  )
  return Boolean(view?.messages?.some(done))
}

export default async function sandboxHostedBoatStep(outer, step, failures) {
  const say = (message) => failures.push(`sandboxHostedBoat: ${message}`)
  const scratch = mkdtempSync(join(tmpdir(), "nessa-sandbox-hosted-boat-"))
  const scenario = join(scratch, "stress.json")
  writeFileSync(scenario, JSON.stringify(stressScenario({ agent: SANDBOX_AGENT })))
  const key = `boat_stress_${randomBytes(24).toString("hex")}`
  const keyFile = join(scratch, "boat-api-key")
  writeFileSync(keyFile, `${key}\n`, { mode: 0o600 })
  const said = []
  let cell
  let own
  let client
  try {
    const { wrapper } = runnerWrapper(scratch, "sandboxHostedBoat", scenario)
    cell = await startHostedCell({ scratch, runner: wrapper, cloud: "boat" })
    await cell.fault({ acceptKey: key })
    own = await startReplicaPair({
      postgres: outer.postgres,
      agent: SANDBOX_AGENT,
      scenario,
      instance: INSTANCE,
      ttlMs: outer.ttlMs,
      environment: {
        ...cell.environment,
        NESSA_SANDBOX_MCP_STAND_IN: join(
          dirname(runnerBinary("sandboxHostedBoat")),
          "nessa-mcp-stand-in",
        ),
        NESSA_SANDBOX_IDLE_SLEEP_MS: String(IDLE_MS),
        NESSA_SANDBOX_SWEEP_MS: "1000",
      },
      beforeListen: ({ env, executable }) => {
        const command = (...more) => {
          const ran = spawnSync(
            executable,
            ["deployment", "set-boat-key", "--key-file", keyFile, ...more],
            { env, encoding: "utf8", timeout: 60_000 },
          )
          const text = `${ran.stdout ?? ""}${ran.stderr ?? ""}`
          said.push(text)
          return { status: ran.status, text }
        }
        const set = command()
        if (set.status !== 0 || !set.text.includes(fingerprint(key)))
          throw new Error(`set-boat-key failed or named another key: ${set.text}`)
        const kept = command("--if-absent")
        if (kept.status !== 0 || !/already stored/.test(kept.text))
          throw new Error(`set-boat-key --if-absent did not keep the key: ${kept.text}`)
      },
    })
    if (said.some((text) => text.includes(key))) say("set-boat-key printed the key")
    const leader = await own.leader()
    client = await own.connect(leader)
    const conversationId = randomUUID()
    await client.conversation.create({ conversationId, agent: SANDBOX_AGENT })
    if (!(await turn(client, conversationId, `${STRESS.reply} on Boat`, 120_000))) {
      say("the first turn on a Boat sandbox never completed")
      return false
    }
    const awake = await until(async () => {
      const { sandbox } = await client.conversation.read(conversationId)
      return sandbox?.state === "awake" && sandbox.generation > 0 ? sandbox : null
    }, 30_000)
    if (!awake) {
      say("the chat's sandbox never woke on Boat")
      return false
    }
    const machines = async (generation) =>
      ((await cell.instances()) ?? []).filter((each) =>
        each.name?.endsWith(`-g${generation}`),
      )
    const [machine] = await machines(awake.generation)
    if (!machine) {
      say(`the fake Boat holds no sandbox for generation ${awake.generation}`)
      return false
    }
    if (machine.token !== machine.name)
      say(
        `the sandbox was created with idempotency key ${machine.token}, not its key name`,
      )
    if (JSON.stringify(machine).includes(key))
      say("the Boat sandbox's labels or answer hold the API key")
    const folder = cell.machine(machine.name)
    const workspace = join(folder, "fs", "workspace")
    if (!existsSync(workspace)) {
      say(`the sandbox's runner made no workspace at ${workspace}`)
      return false
    }
    const text = `written on Boat before the sleep ${randomUUID()}`
    writeFileSync(join(workspace, MARKER), text, { mode: 0o666 })
    const running = recordedRunners(folder)
    const asleep = await until(async () => {
      const { sandbox } = await client.conversation.read(conversationId)
      return sandbox?.state === "asleep" && sandbox.generation === awake.generation
    }, 60_000)
    if (!asleep) say("the idle Boat sandbox never slept")
    if (!(await until(() => !running.some(alive), 30_000)) || running.length === 0)
      say(`the sleep left runners: ${running.filter(alive).join(", ") || "none seen"}`)
    const uploads = cell.bucket.requests.filter((each) => each.method === "PUT")
    if (!uploads.some((each) => each.presigned && each.status === 200))
      say("no runner upload reached the bucket through a signed address")
    if (
      !(await turn(client, conversationId, `${STRESS.reply} after a Boat sleep`, 120_000))
    )
      say("the turn after the sleep never completed")
    const next = await until(async () => {
      const { sandbox } = await client.conversation.read(conversationId)
      return sandbox?.state === "awake" && sandbox.generation > awake.generation
        ? sandbox
        : null
    }, 30_000)
    if (next?.generation !== awake.generation + 1)
      say(
        `after the sleep the sandbox is at ${next?.generation}, not ${awake.generation + 1}`,
      )
    const [woken] = await machines(awake.generation + 1)
    const restored = woken && join(cell.machine(woken.name), "fs", "workspace", MARKER)
    const found = restored && existsSync(restored) ? readFileSync(restored, "utf8") : null
    if (found !== text)
      say(`the woken workspace holds ${JSON.stringify(found)} for the first turn's file`)
    const retired = await until(
      async () =>
        !(await cell.instances()).some((each) => each.name === machine.name) ||
        (await cell.instances()).some((each) => each.name === machine.name && each.gone),
      30_000,
    )
    if (!retired) say("the first generation's Boat sandbox was never retired")
    const records = audited(own.postgres, own.deployment)
    const shape = records.map((each) => each.fields?.fingerprint)
    if (JSON.stringify(shape) !== JSON.stringify([fingerprint(key)]))
      say(`the audit holds ${JSON.stringify(shape)}, not one record for the one key set`)
    if (!records.every((each) => /^operator:.+/.test(each.initiator ?? "")))
      say("the key's audit record does not name the operator who set it")
    if (JSON.stringify(records).includes(key)) say("the audit record holds the key")
    const dump = dumped(own.postgres, own.deployment)
    if (dump.includes(key) || dump.includes(Buffer.from(key).toString("hex")))
      say("the deployment's database holds the Boat key in the clear")
    if (own.logs().includes(key) || cell.said().includes(key))
      say("a gateway or the cell logged the Boat key")
    step.evidence = {
      deployment: own.deployment,
      generations: [awake.generation, next?.generation],
      fingerprint: fingerprint(key),
      sandboxes: (await cell.instances()).map((each) => [each.name, each.state]),
      image: CELL.image,
    }
    return true
  } catch (error) {
    say(error.message)
    return false
  } finally {
    client?.close()
    await own?.close().catch(() => {})
    await cell?.close().catch(() => {})
    rmSync(scratch, { recursive: true, force: true })
  }
}
