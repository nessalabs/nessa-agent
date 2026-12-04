#!/usr/bin/env node
/**
 * The two-replica check (ADR 1705, phase P2-2): two `nessa server` replicas of
 * one shared deployment, one Postgres database between them, and the steps
 * that only a second replica can show:
 *
 * - `leaderKill`: the leader dies mid-turn; the other takes over at a higher
 *   epoch and carries the turn on.
 * - `leaderZombie`: the leader is paused mid-turn and woken after it lost the
 *   lease; its late writes are refused and it exits 75.
 *
 * Usage:
 *   node verification/desktop/scripts/two-replica.mjs --postgres <url> [--agent claude] [--rounds 1] [--out result.json]
 *
 * `--postgres` defaults to $NESSA_STRESS_POSTGRES_URL. Build the gateway
 * first (`cargo build -p nessa-server`). Exit: 0 held, 1 a step failed, 2 the
 * check could not run (no database, no gateway).
 */
import { mkdtempSync, rmSync, writeFileSync } from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { parseArgs } from "node:util"
import { stressScenario } from "../../../scripts/mcp-test-server/scenarios/stress.mjs"
import { startReplicaPair } from "./lib/replica-pair.mjs"
import leaderKill from "./stress-steps/leaderKill.mjs"
import leaderZombie from "./stress-steps/leaderZombie.mjs"

export const STEPS = { leaderKill, leaderZombie }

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
    "node verification/desktop/scripts/two-replica.mjs --postgres <url> [--agent claude] [--rounds 1] [--only leaderKill,leaderZombie] [--out file]",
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
  try {
    pair = await startReplicaPair({
      postgres: values.postgres,
      agent: values.agent,
      scenario,
    })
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
    rmSync(directory, { recursive: true, force: true })
  }
}
const text = `${JSON.stringify(result, null, 2)}\n`
if (values.out) writeFileSync(values.out, text)
else process.stdout.write(text)
for (const failure of result.failures) log(`FAILED ${failure}`)
process.exit(status)
