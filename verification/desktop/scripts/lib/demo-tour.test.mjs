import { strict as assert } from "node:assert"
import { spawnSync } from "node:child_process"
import {
  existsSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from "node:fs"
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
import { TOUR_CHATS, gitTooOld, tourRepository, withoutGitPlaces } from "./demo-seed.mjs"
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

test("the tour repository is a branch with nothing changed yet, made apart from the caller's git", (t) => {
  if (gitTooOld() === "git was not found") return t.skip("no git here")
  const scratch = mkdtempSync(join(tmpdir(), "demo-tour-"))
  t.after(() => rmSync(scratch, { recursive: true, force: true }))
  const outer = join(scratch, "outer.git")
  const hooks = join(scratch, "hooks")
  const marker = join(scratch, "hook-ran")
  mkdirSync(hooks)
  for (const hook of ["post-commit", "post-checkout"])
    writeFileSync(join(hooks, hook), `#!/bin/sh\ntouch "${marker}"\nexit 1\n`, {
      mode: 0o755,
    })
  const { folder, note } = tourRepository(scratch, null, {
    ...process.env,
    GIT_DIR: outer,
    GIT_WORK_TREE: scratch,
    GIT_INDEX_FILE: join(scratch, "outer.index"),
    GIT_CONFIG_COUNT: "1",
    GIT_CONFIG_KEY_0: "core.hooksPath",
    GIT_CONFIG_VALUE_0: hooks,
  })
  assert.equal(note, null)
  assert.ok(!existsSync(outer))
  assert.ok(!existsSync(marker))
  assert.ok(!existsSync(join(scratch, "outer.index")))
  const git = (...args) =>
    spawnSync("git", args, {
      cwd: folder,
      env: { ...withoutGitPlaces(process.env), GIT_CONFIG_GLOBAL: "/dev/null" },
      encoding: "utf8",
    }).stdout.trim()
  assert.equal(git("branch", "--show-current"), "tour/cache-reads")
  assert.equal(git("status", "--porcelain"), "")
  assert.equal(readFileSync(join(folder, ".gitignore"), "utf8"), "reports/\n")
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
