#!/usr/bin/env node
import { mkdtempSync, rmSync, writeFileSync } from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { parseArgs } from "node:util"
import { stressScenario } from "../../../scripts/mcp-test-server/scenarios/stress.mjs"
import { startReplicaPair } from "./lib/replica-pair.mjs"
import leaderKill from "./stress-steps/leaderKill.mjs"
import leaderKillMidSave from "./stress-steps/leaderKillMidSave.mjs"
import leaderRelay from "./stress-steps/leaderRelay.mjs"
import leaderZombie from "./stress-steps/leaderZombie.mjs"
import hostedFailover from "./stress-steps/hostedFailover.mjs"
import { startFakeOidc } from "./lib/fake-oidc.mjs"

export const STEPS = {
  leaderKill,
  leaderKillMidSave,
  leaderRelay,
  leaderZombie,
  hostedFailover,
}

const { values } = parseArgs({
  options: {
    postgres: { type: "string", default: process.env.NESSA_STRESS_POSTGRES_URL },
    agent: { type: "string", default: "claude" },
    rounds: { type: "string", default: "1" },
    only: { type: "string" },
    out: { type: "string" },
    help: { type: "boolean", short: "h", default: false },
  },
})

if (values.help) {
  console.error(
    "node verification/desktop/scripts/two-replica.mjs --postgres <url> [--agent claude] [--rounds 1] [--only leaderKill,leaderKillMidSave,leaderRelay,leaderZombie,hostedFailover] [--out file]",
  )
  process.exit(0)
}

const log = (...parts) => console.error("[two-replica]", ...parts)
const result = { check: "two-replica", steps: [], failures: [] }
let status = 0
if (!values.postgres) {
  result.notRun = "no Postgres URL: pass --postgres or set NESSA_STRESS_POSTGRES_URL"
  status = 2
} else {
  const directory = mkdtempSync(join(tmpdir(), "nessa-two-replica-"))
  const scenario = join(directory, "stress.json")
  writeFileSync(scenario, JSON.stringify(stressScenario({ agent: values.agent })))
  const chosen = values.only ? values.only.split(",") : Object.keys(STEPS)
  let pair = null
  const idp = chosen.includes("hostedFailover") ? await startFakeOidc({ ttl: 30 }) : null
  try {
    pair = await startReplicaPair({
      postgres: values.postgres,
      agent: values.agent,
      scenario,
      environment: idp?.environment() ?? {},
    })
    pair.idp = idp
    await pair.start("b")
    for (let round = 0; round < Number(values.rounds); round += 1)
      for (const name of chosen) {
        const step = { kind: name, index: round }
        const before = result.failures.length
        const started = Date.now()
        log(`${name} ${round + 1}`)
        await STEPS[name](pair, step, result.failures)
        result.steps.push({
          kind: name,
          round,
          ms: Date.now() - started,
          held: result.failures.length === before,
          evidence: step.evidence,
        })
      }
    if (result.failures.length) {
      status = 1
      log(pair.logs())
    }
  } catch (error) {
    result.failures.push(`could not run: ${error.message}`)
    status = result.steps.length ? 1 : 2
    if (pair) log(pair.logs())
  } finally {
    await pair?.close().catch((error) => log(`cleanup: ${error.message}`))
    await idp?.close()
    rmSync(directory, { recursive: true, force: true })
  }
}
const text = `${JSON.stringify(result, null, 2)}\n`
if (values.out) writeFileSync(values.out, text)
else process.stdout.write(text)
for (const failure of result.failures) log(`FAILED ${failure}`)
process.exit(status)
