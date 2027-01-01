import assert from "node:assert/strict"
import test from "node:test"
import { CHECKS, judge } from "./judge.mjs"

const good = {
  vaultKey: true,
  first: { windowMs: 2900, readyMs: 4700, prompts: 0 },
  again: { windowMs: 500, readyMs: 1900, prompts: 0 },
  next: { windowMs: 500, readyMs: 4300, prompts: 1 },
  reconnect: { lost: 200, back: 2100 },
  running: { windows: 1, panels: 1, gateways: 1 },
}
const result = (check, change) => judge({ ...good, ...change })[check].result

test("a good walk works everywhere", () => {
  for (const check of Object.keys(CHECKS)) assert.equal(result(check, {}), "works", check)
})

test("a walk that saw nothing never counts as working", () => {
  for (const [check, { result: said }] of Object.entries(judge({})))
    assert.equal(said, "unknown", check)
})

test("three questions after an update are broken, and so is one at any other start", () => {
  assert.equal(result("prompts-update", { next: { prompts: 3 } }), "broken")
  assert.equal(result("prompts-update", { again: { prompts: 1 } }), "broken")
  assert.equal(result("prompts-update", { first: undefined }), "unknown")
})

test("an update without a vault key proves nothing about questions", () => {
  assert.equal(result("prompts-update", { vaultKey: false }), "unknown")
})

test("a slow start is broken even when another start was not measured", () => {
  assert.equal(result("startup", { again: { windowMs: 9000 } }), "broken")
  assert.equal(result("startup", { first: undefined, again: { windowMs: 9000 } }), "broken")
  assert.equal(result("startup", { first: undefined }), "unknown")
})

test("a connection that stays away or comes back late is broken", () => {
  assert.equal(result("reconnect", { reconnect: { lost: 100 } }), "broken")
  assert.equal(result("reconnect", { reconnect: { lost: 100, back: 12_000 } }), "broken")
  assert.equal(result("reconnect", { reconnect: {} }), "works")
})

test("a second panel or an old server left behind is broken", () => {
  assert.equal(result("quits", { running: { windows: 1, panels: 2, gateways: 1 } }), "broken")
  assert.equal(result("quits", { running: { windows: 1, panels: 1, gateways: 2 } }), "broken")
})
