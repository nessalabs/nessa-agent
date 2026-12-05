import { strict as assert } from "node:assert"
import { spawnSync } from "node:child_process"
import { existsSync, mkdtempSync, readFileSync, rmSync } from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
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
import { TOUR_CHATS, gitTooOld, tourRepository } from "./demo-seed.mjs"
import { demoPlan, demoSpec } from "./demo-plan.mjs"

const scenario = parseScenario(demoScenario())
const kinds = (text) => turnFor(scenario, text).steps.map((step) => step.do)
const resent = (text) =>
  "[Your last turn on this request ended early because the agent failed, so it is sent again now.]\n\nThe request was:\n\n" +
  text

test("the tour seeds one chat for every tour turn, each with its own title", () => {
  assert.deepEqual(TOUR_CHATS.map((chat) => chat.kind).sort(), Object.keys(TOUR).sort())
  assert.equal(new Set(TOUR_CHATS.map((chat) => chat.title)).size, TOUR_CHATS.length)
  for (const chat of TOUR_CHATS)
    assert.ok(["completed", "failed", "question", "permission"].includes(chat.shows))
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
      ...plan.projects.flatMap((project) =>
        project.chats.flatMap((chat) => chat.prompts),
      ),
      ...plan.loose.flatMap((chat) => chat.prompts),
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

test("the tour repository is a branch with nothing changed yet, made apart from the caller's git", () => {
  const scratch = mkdtempSync(join(tmpdir(), "demo-tour-"))
  const outer = { ...process.env }
  try {
    process.env.GIT_DIR = join(scratch, "not-this.git")
    process.env.GIT_WORK_TREE = scratch
    const { folder, note } = tourRepository(scratch, null)
    assert.equal(note, null)
    assert.ok(!existsSync(process.env.GIT_DIR))
    delete process.env.GIT_DIR
    delete process.env.GIT_WORK_TREE
    const git = (...args) =>
      spawnSync("git", args, { cwd: folder, encoding: "utf8" }).stdout.trim()
    if (git("--version") === "") return
    assert.equal(git("branch", "--show-current"), "tour/cache-reads")
    assert.equal(git("status", "--porcelain"), "")
    assert.equal(readFileSync(join(folder, ".gitignore"), "utf8"), "reports/\n")
  } finally {
    process.env = outer
    rmSync(scratch, { recursive: true, force: true })
  }
})

test("an old git leaves the tour a plain folder and says why", () => {
  const scratch = mkdtempSync(join(tmpdir(), "demo-tour-"))
  try {
    const { folder, note } = tourRepository(scratch, "git 2.43 is older than 2.44")
    assert.equal(
      note,
      "git 2.43 is older than 2.44, so the tour's Changes row stays hidden",
    )
    assert.ok(existsSync(join(folder, "src/compute.ts")))
    assert.ok(!existsSync(join(folder, ".git")))
  } finally {
    rmSync(scratch, { recursive: true, force: true })
  }
})
