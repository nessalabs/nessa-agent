import { strict as assert } from "node:assert"
import { test } from "node:test"
import {
  TOUR,
  TOUR_REPORT,
  demoScenario,
} from "../../../../scripts/mcp-test-server/scenarios/demo.mjs"
import {
  parseScenario,
  turnFor,
} from "../../../../scripts/mcp-test-server/scripted-scenario.mjs"
import { TOUR_CHATS, gitTooOld } from "./demo-seed.mjs"
import { demoPlan, demoSpec } from "./demo-plan.mjs"

const scenario = parseScenario(demoScenario())
const kinds = (text) => turnFor(scenario, text).steps.map((step) => step.do)
const resent = (text) =>
  "[Your last turn on this request ended early because the agent failed, so it is sent again now.]\n\nThe request was:\n\n" +
  text

test("the tour seeds one chat for every tour turn, each with its own title", () => {
  assert.deepEqual(TOUR_CHATS.map((chat) => chat.kind).sort(), Object.keys(TOUR).sort())
  assert.equal(new Set(TOUR_CHATS.map((chat) => chat.title)).size, TOUR_CHATS.length)
})

test("each tour prompt reaches the turn that shows its surface", () => {
  assert.deepEqual(kinds(TOUR.changes).filter((kind) => kind === "edit").length, 2)
  const plan = turnFor(scenario, TOUR.plan).steps[0]
  assert.equal(plan.tool, "update_plan")
  assert.ok(kinds(TOUR.question).includes("question"))
  assert.ok(kinds(TOUR.permission).includes("permission"))
  const publish = turnFor(scenario, TOUR.publish).steps
  assert.equal(publish[0].do, "write")
  assert.equal(publish[1].tool, "publish_file")
  assert.equal(publish[1].arguments.path, TOUR_REPORT)
  assert.deepEqual(kinds(TOUR.limit), ["usage-limit"])
  assert.ok(
    turnFor(scenario, TOUR.table).steps[0].chunks.some((chunk) =>
      chunk.includes("| ---"),
    ),
  )
})

test("a retried overload recovers, and a failing turn fails on every try without echoing the request", () => {
  assert.deepEqual(kinds(TOUR.retry), ["fail"])
  assert.deepEqual(kinds(resent(TOUR.retry)), ["text", "end"])
  assert.deepEqual(kinds(TOUR.fail), ["fail"])
  assert.deepEqual(kinds(resent(TOUR.fail)), ["fail"])
})

test("no seeded demo prompt reaches a tour turn", () => {
  const triggers = Object.values(TOUR)
  for (const size of ["small", "medium"]) {
    const plan = demoPlan(demoSpec({ size, longTurns: 4 }))
    const prompts = [
      ...(plan.chats ?? []).flatMap((chat) => chat.prompts),
      ...(plan.long ? plan.long.prompts : []),
    ]
    assert.ok(prompts.length > 0)
    for (const said of prompts)
      assert.ok(!triggers.some((when) => said.text.includes(when)), said.text)
  }
})

test("the demo says when git is too old for the Changes row", () => {
  assert.equal(gitTooOld("git version 2.43.0"), "git 2.43 is older than 2.44")
  assert.equal(
    gitTooOld("git version 2.39.5 (Apple Git-154)"),
    "git 2.39 is older than 2.44",
  )
  assert.equal(gitTooOld("git version 2.44.0"), null)
  assert.equal(gitTooOld("git version 3.0.1"), null)
  assert.equal(gitTooOld(""), "git was not found")
})
