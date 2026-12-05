#!/usr/bin/env node
import { mkdtempSync, rmSync, writeFileSync } from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { parseArgs } from "node:util"
import { stressScenario } from "../../../scripts/mcp-test-server/scenarios/stress.mjs"
import { CannotRun } from "./lib/cli.mjs"
import {
  chosenActions,
  knobsFrom,
  loadActions,
  planWaves,
} from "./lib/enterprise-chaos-plan.mjs"
import { startReplicaPair } from "./lib/replica-pair.mjs"
import { neededBy, startFixtures } from "./lib/stress-fixtures.mjs"

const { values } = parseArgs({
  options: {
    postgres: { type: "string", default: process.env.NESSA_STRESS_POSTGRES_URL },
    agent: { type: "string", default: "claude" },
    seed: { type: "string" },
    waves: { type: "string" },
    only: { type: "string" },
    out: { type: "string" },
    help: { type: "boolean", short: "h", default: false },
  },
})

const actions = await loadActions()

if (values.help) {
  console.error(
    `node verification/desktop/scripts/enterprise-chaos.mjs --postgres <url> [--seed 1] [--waves 0] [--only ${Object.keys(actions).join(",")}] [--out file]`,
  )
  process.exit(0)
}

const log = (...parts) => console.error("[enterprise-chaos]", ...parts)

async function runChaos({ knobs, chosen, postgres, agent }) {
  const waves = planWaves(knobs, chosen)
  const result = { check: "enterprise-chaos", knobs, waves: [], failures: [] }
  if (waves.length === 0) return { result, status: 0 }
  if (!postgres) {
    result.notRun = "no Postgres URL: pass --postgres or set NESSA_STRESS_POSTGRES_URL"
    return { result, status: 2 }
  }
  const directory = mkdtempSync(join(tmpdir(), "nessa-enterprise-chaos-"))
  const used = [...new Set(waves.map((each) => each.kind))].map((kind) => chosen[kind])
  let fixtureSet = null
  let pair = null
  let status = 0
  try {
    fixtureSet = await startFixtures(
      neededBy(used.map((action) => ({ pair: { needs: action.needs } }))),
      {
        directory,
        postgres,
        harness: "pair",
        knobs,
        agent,
      },
    )
    const scenario = join(directory, "stress.json")
    writeFileSync(scenario, JSON.stringify(stressScenario({ agent })))
    pair = await startReplicaPair({
      postgres,
      agent,
      scenario,
      environment: fixtureSet.environment,
    })
    pair.fixtures = fixtureSet.handles
    await pair.start("b")
    const world = { pair, fixtures: fixtureSet.handles, knobs }
    let highest = (await pair.leader()).epoch()
    if (highest === null)
      throw new Error("the first leader's epoch cannot be read from its log")
    for (const { wave, kind } of waves) {
      const started = Date.now()
      log(`wave ${wave + 1}: ${kind}`)
      const effect = await chosen[kind].apply(world)
      const leader = await pair.leader().catch((error) => {
        result.failures.push(`wave ${wave + 1} ${kind}: ${error.message}`)
        return null
      })
      const epoch = leader?.epoch() ?? null
      if (leader && epoch === null)
        result.failures.push(
          `wave ${wave + 1} ${kind}: the leader's epoch cannot be read from its log`,
        )
      else if (leader && epoch < highest)
        result.failures.push(
          `wave ${wave + 1} ${kind}: the leader's epoch ${epoch} is below ${highest}`,
        )
      highest = Math.max(highest, epoch ?? highest)
      result.waves.push({
        wave,
        kind,
        ms: Date.now() - started,
        effect,
        leader: leader?.slot ?? null,
        epoch,
      })
      if (result.failures.length) break
    }
    if (result.failures.length) {
      status = 1
      log(pair.logs())
    }
  } catch (error) {
    if (error instanceof CannotRun) result.notRun = error.message
    else result.failures.push(`could not run: ${error.message}`)
    status = error instanceof CannotRun ? 2 : 1
    if (pair) log(pair.logs())
  } finally {
    await pair?.close().catch((error) => log(`cleanup: ${error.message}`))
    await fixtureSet?.close().catch((error) => log(`cleanup: ${error.message}`))
    rmSync(directory, { recursive: true, force: true })
  }
  return { result, status }
}

let outcome
try {
  outcome = await runChaos({
    knobs: knobsFrom({ seed: values.seed, waves: values.waves }),
    chosen: chosenActions(actions, values.only),
    postgres: values.postgres,
    agent: values.agent,
  })
} catch (error) {
  outcome = {
    result: { check: "enterprise-chaos", failures: [error.message] },
    status: 2,
  }
}
const text = `${JSON.stringify(outcome.result, null, 2)}\n`
if (values.out) writeFileSync(values.out, text)
else process.stdout.write(text)
for (const failure of outcome.result.failures) log(`FAILED ${failure}`)
process.exit(outcome.status)
