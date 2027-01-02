import assert from "node:assert/strict"
import test from "node:test"
import { isThrowaway, openMac } from "./mac.mjs"

test("only a Mac that GitHub throws away may be walked on", () => {
  assert.equal(isThrowaway("darwin", { RUNNER_ENVIRONMENT: "github-hosted" }), true)
  assert.equal(isThrowaway("darwin", {}), false)
  assert.equal(isThrowaway("darwin", { CI: "true", GITHUB_ACTIONS: "true" }), false)
  assert.equal(isThrowaway("darwin", { RUNNER_ENVIRONMENT: "self-hosted" }), false)
  assert.equal(isThrowaway("linux", { RUNNER_ENVIRONMENT: "github-hosted" }), false)
})

test("anyone's own computer is refused before anything is touched", () => {
  const before = process.env.RUNNER_ENVIRONMENT
  delete process.env.RUNNER_ENVIRONMENT
  try {
    assert.throws(() => openMac("/nowhere/hands", "/nowhere"), /throws away/)
  } finally {
    if (before !== undefined) process.env.RUNNER_ENVIRONMENT = before
  }
})
