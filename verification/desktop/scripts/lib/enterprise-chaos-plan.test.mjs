import { strict as assert } from "node:assert"
import { spawn } from "node:child_process"
import { randomUUID } from "node:crypto"
import { readdirSync, readFileSync } from "node:fs"
import { test } from "node:test"
import { fileURLToPath } from "node:url"

import {
  chosenActions,
  knobsFrom,
  loadActions,
  planWaves,
} from "./enterprise-chaos-plan.mjs"
import { fixtures } from "./stress-fixtures.mjs"

const driver = fileURLToPath(new URL("../enterprise-chaos.mjs", import.meta.url))

function marked(marker) {
  const found = []
  for (const pid of readdirSync("/proc").filter((entry) => /^\d+$/.test(entry))) {
    try {
      if (readFileSync(`/proc/${pid}/environ`, "utf8").includes(marker))
        found.push(Number(pid))
    } catch {
      continue
    }
  }
  return found
}

function run(args, env = {}) {
  return new Promise((resolve) => {
    const child = spawn(process.execPath, [driver, ...args], {
      env: { ...process.env, ...env },
      stdio: ["ignore", "pipe", "pipe"],
    })
    let stdout = ""
    child.stdout.on("data", (chunk) => (stdout += chunk))
    child.stderr.resume()
    child.on("exit", (code) => resolve({ code, stdout }))
  })
}

test("every chaos action file is valid and needs only known fixtures", async () => {
  const actions = await loadActions()
  assert.ok(Object.keys(actions).length > 0)
  for (const action of Object.values(actions))
    for (const need of action.needs)
      assert.ok(Object.hasOwn(fixtures, need), `${action.kind} needs ${need}`)
})

test("a seed gives the same waves, zero waves give none, and weights choose among the actions", () => {
  const actions = { a: { weight: 1 }, b: { weight: 3 } }
  assert.deepEqual(planWaves({ seed: 4, waves: 0 }, actions), [])
  assert.deepEqual(planWaves({ seed: 4, waves: 5 }, {}), [])
  const one = planWaves({ seed: 4, waves: 200 }, actions)
  assert.deepEqual(one, planWaves({ seed: 4, waves: 200 }, actions))
  assert.notDeepEqual(one, planWaves({ seed: 5, waves: 200 }, actions))
  const counts = one.reduce(
    (tally, { kind }) => ({ ...tally, [kind]: (tally[kind] ?? 0) + 1 }),
    {},
  )
  assert.ok(counts.b > counts.a)
  assert.deepEqual(
    one.map(({ wave }) => wave),
    one.map((_, at) => at),
  )
})

test("knobs and the chosen actions refuse what they cannot run", () => {
  assert.deepEqual(knobsFrom({}, {}), { seed: 1, waves: 0 })
  assert.deepEqual(knobsFrom({ waves: "3" }, { NESSA_ENTERPRISE_CHAOS_SEED: "9" }), {
    seed: 9,
    waves: 3,
  })
  assert.throws(() => knobsFrom({ waves: "-1" }, {}), /whole number/)
  assert.throws(() => chosenActions({ a: {} }, "a,nope"), /no chaos action nope/)
  assert.deepEqual(Object.keys(chosenActions({ a: {}, b: {} }, "b")), ["b"])
})

test("the driver with zero actions exits 0 and leaves nothing running", async () => {
  const marker = `NESSA_CHAOS_MARK_${randomUUID()}`
  const { code, stdout } = await run(["--waves", "0"], {
    [marker]: "1",
    NESSA_STRESS_POSTGRES_URL: "",
  })
  assert.equal(code, 0)
  const report = JSON.parse(stdout)
  assert.deepEqual(report.waves, [])
  assert.deepEqual(report.failures, [])
  assert.deepEqual(marked(marker), [])
})

test("the driver refuses an unknown action without starting anything", async () => {
  const marker = `NESSA_CHAOS_MARK_${randomUUID()}`
  const { code } = await run(["--waves", "1", "--only", "nope"], { [marker]: "1" })
  assert.equal(code, 2)
  assert.deepEqual(marked(marker), [])
})
