import { strict as assert } from "node:assert"
import { readdirSync, readFileSync } from "node:fs"
import { test } from "node:test"

import { knobsFrom, plan } from "./stress-plan.mjs"
import { stepPlans, steps } from "./stress-steps.mjs"

const directory = new URL("../stress-steps/", import.meta.url)

test("every kind a plan names has a step file", () => {
  const raised = Object.fromEntries(
    Object.values(stepPlans)
      .filter(Boolean)
      .map((each) => [each.knob, "2"]),
  )
  for (const flags of [{}, raised])
    for (const scenario of ["full", "ask-only"])
      for (const step of plan(knobsFrom(flags, {}), scenario))
        assert.equal(
          typeof steps[step.kind],
          "function",
          `no stress-steps/${step.kind}.mjs`,
        )
})

test("no step file imports the plan or the step registry", () => {
  // The registry loads every step with top-level await, so a step that
  // imported it (directly or through the plan) would wait on itself.
  for (const file of readdirSync(directory).filter((each) => each.endsWith(".mjs"))) {
    const source = readFileSync(new URL(file, directory), "utf8")
    assert.doesNotMatch(source, /from "\.\.\/lib\/stress-(plan|steps)\.mjs"/, file)
  }
})

test("raising a step placed after the shuffle changes no other step of any seed", () => {
  // A raise moves the chat to Full, which the steps after it then run at.
  const after = Object.entries(stepPlans)
    .filter(([kind, each]) => each && "after" in each && kind !== "raise")
    .map(([, each]) => each)
  assert.ok(after.length > 0)
  for (const each of after)
    for (const seed of [1, 9, 13]) {
      const knobs = knobsFrom({ seed: String(seed) }, {})
      const kept = (count) =>
        plan({ ...knobs, [each.knob]: count })
          .filter((step) => stepPlans[step.kind] !== each)
          .map(({ index: _index, ...step }) => step)
      assert.deepEqual(kept(4), kept(0), `${each.knob} at seed ${seed}`)
      assert.deepEqual(kept(1), kept(0), `${each.knob} at seed ${seed}`)
    }
})
