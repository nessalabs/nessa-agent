import assert from "node:assert/strict"
import { test } from "node:test"

import { reportStressStep } from "./stress-step-evidence.mjs"
import { withVoiceFixtureEvidence } from "./voice-fixture-evidence.mjs"

const key = "disposable-voice-fixture-sentinel"

test("reports both leaks emitted by a refused reset without replacing the refusal", async () => {
  const log = []
  const audit = []
  const step = { kind: "voice" }
  const report = await reportStressStep(
    { add: (entry) => entry },
    { name: "voice" },
    step,
    (failures) =>
      withVoiceFixtureEvidence(
        async () => {
          log.push(`refused reset ${key}`)
          audit.push(JSON.stringify({ kind: "fixture_forget_refused", key }))
          throw new Error("fixture reset refused")
        },
        { key, failures, readLog: () => log, readAudit: () => audit },
      ),
  )
  assert.equal(report.error, "fixture reset refused")
  assert.deepEqual(report.failures, [
    "the gateway logged the voice key",
    "a voice audit record holds the key",
  ])
  assert(!JSON.stringify(report).includes(key))
})

test("records an unreadable source without skipping the other source or a prior failure", async () => {
  const failures = ["Talk did not ask for the key"]
  await withVoiceFixtureEvidence(() => undefined, {
    key,
    failures,
    readLog: () => {
      throw new Error("unreadable")
    },
    readAudit: () => [key],
  })
  assert.deepEqual(failures, [
    "Talk did not ask for the key",
    "could not inspect the gateway log for the fake voice key",
    "a voice audit record holds the key",
  ])
})

test("observes clean success and clean no-op without changing their outcomes", async () => {
  const failures = []
  let reads = 0
  const read = () => {
    reads += 1
    return ["no fake key"]
  }
  const evidence = { key, failures, readLog: read, readAudit: read }
  assert.equal(await withVoiceFixtureEvidence(() => "removed", evidence), "removed")
  assert.equal(await withVoiceFixtureEvidence(() => undefined, evidence), undefined)
  assert.equal(reads, 4)
  assert.deepEqual(failures, [])
})
