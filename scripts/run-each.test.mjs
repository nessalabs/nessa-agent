import assert from "node:assert/strict"
import { spawnSync } from "node:child_process"
import test from "node:test"

import { runEach } from "./run-each.mjs"

test("every script runs, and each one that failed is named", () => {
  const ran = []
  const failed = runEach(["format:check", "lint", "typecheck"], (script) => {
    ran.push(script)
    return script === "lint" ? 0 : 1
  })
  assert.deepEqual(ran, ["format:check", "lint", "typecheck"])
  assert.deepEqual(failed, ["format:check", "typecheck"])
})

test("the command refuses to pass when it was given nothing to run", () => {
  const empty = spawnSync(process.execPath, ["scripts/run-each.mjs"], {
    cwd: new URL("..", import.meta.url),
    encoding: "utf8",
  })
  assert.equal(empty.status, 2)
  assert.match(empty.stderr, /^usage:/)
})
