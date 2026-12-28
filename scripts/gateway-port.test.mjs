import assert from "node:assert/strict"
import test from "node:test"

import { gatewayPort, selectedPort, selectedStage } from "./gateway-port.mjs"

test("the developer recipe defaults a missing stage to dev", () => {
  assert.equal(selectedStage({}), "dev")
  assert.equal(selectedStage({ NESSA_STAGE: "" }), "dev")
  assert.equal(selectedPort({}), gatewayPort("dev"))
})

test("the stage the environment selects is the one answered for", () => {
  assert.equal(selectedStage({ NESSA_STAGE: "ci" }), "ci")
  assert.equal(selectedPort({ NESSA_STAGE: "ci" }), gatewayPort("ci"))
  assert.equal(selectedPort({ NESSA_STAGE: "prod" }), gatewayPort("prod"))
  assert.equal(selectedStage({ NESSA_STAGE: " ci " }), "ci")
})

test("a stage the server would refuse is refused here, in the same words", () => {
  for (const named of ["Dev", "DEV", "Prod"]) {
    assert.throws(() => selectedStage({ NESSA_STAGE: named }), /is not a stage/)
  }
  assert.throws(() => selectedStage({ NESSA_STAGE: "staging" }), /dev, ci, alpha, prod/)
})

test("a name every object answers to is not a stage here either", () => {
  for (const named of [
    "toString",
    "constructor",
    "valueOf",
    "hasOwnProperty",
    "isPrototypeOf",
    "propertyIsEnumerable",
    "toLocaleString",
    "__proto__",
  ]) {
    assert.throws(() => selectedStage({ NESSA_STAGE: named }), /is not a stage/)
    assert.throws(() => selectedPort({ NESSA_STAGE: named }), /is not a stage/)
    assert.throws(() => gatewayPort(named), /No gateway port/)
  }
})

test("an explicit port wins, because it wins for the server too", () => {
  assert.equal(selectedPort({ NESSA_PORT: "7999" }), 7999)
  assert.equal(selectedPort({ NESSA_STAGE: "ci", NESSA_PORT: "7999" }), 7999)
  assert.equal(selectedPort({ NESSA_PORT: "  " }), gatewayPort("dev"))
})

test("a stage or port that is not one is refused rather than guessed", () => {
  assert.throws(() => selectedPort({ NESSA_PORT: "no" }), /not a port/)
  assert.throws(() => selectedPort({ NESSA_PORT: "70000" }), /not a port/)
})
